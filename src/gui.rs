//! The lobbyguard window.

use std::{
    net::Ipv4Addr,
    path::PathBuf,
    str::FromStr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use egui::{
    vec2, Align, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke,
    TextEdit, TextStyle, Ui,
};
use egui_extras::{Column, TableBuilder};

use crate::{
    cidr::Ipv4Net,
    config::{self, Config, Friend},
    engine::{self, Engine, EngineStatus, Shared},
    policy::Mode,
    state::{LogEntry, LogKind, PeerKind, PeerRow, State},
    theme::*,
};

const MODES: [(Mode, &str, &str); 5] = [
    (
        Mode::Solo,
        "Solo",
        "Block every player. Rockstar services stay reachable.",
    ),
    (
        Mode::Whitelist,
        "Friends only",
        "Only people on your friends list can connect.",
    ),
    (
        Mode::Lock,
        "Lock lobby",
        "Keep the players you're with, block anyone new.",
    ),
    (
        Mode::Blacklist,
        "Blacklist",
        "Everyone except the addresses you've blacklisted.",
    ),
    (
        Mode::Open,
        "Open",
        "No filtering. See who you're connected to.",
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Players,
    Friends,
    Blacklist,
    Activity,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogFilter {
    All,
    Blocks,
    Allows,
    System,
}

enum PeerAction {
    Pin(Ipv4Addr, Option<bool>),
    Befriend(Ipv4Addr),
}

struct Banner {
    title: String,
    body: String,
}

/// Everything the window needs from the shared state, copied once per frame
/// so the lock is held only briefly.
struct Snapshot {
    mode: Mode,
    members: usize,
    allowed: u64,
    dropped: u64,
    rockstar_count: usize,
    rockstar_source: String,
    peers: Vec<PeerRow>,
    log: Vec<LogEntry>,
    friends: Vec<(Ipv4Net, String)>,
}

impl Snapshot {
    fn recent_players(&self) -> (usize, usize) {
        let recent = self.peers.iter().filter(|r| {
            r.ago < Duration::from_secs(120)
                && matches!(
                    r.kind,
                    PeerKind::Player | PeerKind::Member | PeerKind::Friend(_)
                )
        });
        let (mut total, mut blocked) = (0, 0);
        for r in recent {
            total += 1;
            if r.allowed == Some(false) {
                blocked += 1;
            }
        }
        (total, blocked)
    }
}

pub struct GuiApp {
    state: Shared,
    engine: Engine,
    exe_dir: PathBuf,
    cfg_path: PathBuf,
    cfg: Config,
    settings: SettingsDraft,
    tab: Tab,
    peer_filter: String,
    hide_rockstar: bool,
    log_filter: LogFilter,
    new_friend_name: String,
    new_friend_addr: String,
    friend_error: Option<String>,
    new_block: String,
    block_error: Option<String>,
    banner: Option<Banner>,
    /// This PC's LAN address, for the "use this PC's network" shortcut.
    local_ip: Option<Ipv4Addr>,
}

impl GuiApp {
    pub fn new(config_override: Option<PathBuf>, mode_override: Option<Mode>) -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        #[cfg(feature = "demo")]
        let config_override = config_override.or_else(|| Some(crate::demo::config_path()));
        let cfg_path = config_override.unwrap_or_else(|| exe_dir.join("config.toml"));

        let mut banner = None;
        if !cfg_path.exists() {
            if let Err(e) = config::write_default(&cfg_path) {
                banner = Some(Banner {
                    title: "Couldn't create config.toml".into(),
                    body: format!("{e:#}"),
                });
            }
        }
        let cfg = match config::load(&cfg_path) {
            Ok(c) => c,
            Err(e) => {
                banner = Some(Banner {
                    title: "config.toml has an error".into(),
                    body: format!("{e:#}\nRunning with default settings. Saving in the app will overwrite the file."),
                });
                Config::default()
            }
        };

        let mode = mode_override.unwrap_or(cfg.default_mode);
        let state: Shared = Arc::new(Mutex::new(State::new(&cfg, mode)));
        if config::has_hostnames(&cfg.friends) {
            engine::resolve_friends_async(state.clone(), true);
        }
        if cfg.rockstar.auto_update && !cfg.rockstar.asns.is_empty() {
            engine::spawn_range_updater(
                state.clone(),
                cfg.rockstar.asns.clone(),
                cfg_path.with_file_name("rockstar_ranges.cache"),
            );
        }
        engine::spawn_friend_resolver(state.clone());

        let mut engine = Engine::new(state.clone());
        #[cfg(not(feature = "demo"))]
        engine.start(&exe_dir, &cfg.ports);
        #[cfg(feature = "demo")]
        {
            engine.status = engine::EngineStatus::Running;
            crate::demo::seed(&state);
        }

        Self {
            state,
            engine,
            exe_dir,
            cfg_path,
            settings: SettingsDraft::from_config(&cfg),
            cfg,
            tab: Tab::Players,
            peer_filter: String::new(),
            hide_rockstar: true,
            log_filter: LogFilter::All,
            new_friend_name: String::new(),
            new_friend_addr: String::new(),
            friend_error: None,
            new_block: String::new(),
            block_error: None,
            banner,
            local_ip: if cfg!(feature = "demo") {
                Some(Ipv4Addr::new(192, 168, 178, 20))
            } else {
                detect_local_ipv4()
            },
        }
    }

    fn snapshot(&self) -> Snapshot {
        let now = Instant::now();
        let st = self.state.lock().unwrap();
        Snapshot {
            mode: st.policy.mode,
            members: st.policy.members.len(),
            allowed: st.allowed,
            dropped: st.dropped,
            rockstar_count: st.policy.rockstar.len(),
            rockstar_source: st.rockstar_source.clone(),
            peers: st.peer_rows(now),
            log: if self.tab == Tab::Activity {
                st.log.iter().cloned().collect()
            } else {
                Vec::new()
            },
            friends: st.policy.friends.clone(),
        }
    }

    fn start_engine(&mut self) {
        let ports = self.cfg.ports.clone();
        self.engine.start(&self.exe_dir, &ports);
    }

    fn set_mode(&self, mode: Mode) {
        self.state.lock().unwrap().set_mode(mode, Instant::now());
    }

    /// Saves config.toml and applies it to the running filter.
    fn persist(&mut self) {
        if let Err(e) = config::save(&self.cfg_path, &self.cfg) {
            self.banner = Some(Banner {
                title: "Couldn't save settings".into(),
                body: format!("{e:#}"),
            });
        }
        self.state.lock().unwrap().apply_config(&self.cfg);
        if config::has_hostnames(&self.cfg.friends) {
            engine::resolve_friends_async(self.state.clone(), true);
        }
    }

    // ── Chrome ──────────────────────────────────────────────────────────

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(56.0)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(20.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(4.0, 22.0), Sense::hover());
                    gradient_rect(ui.painter(), mark, PINK, ORANGE, false);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("LOBBYGUARD")
                            .family(semibold())
                            .size(16.0)
                            .extra_letter_spacing(2.5)
                            .color(TEXT),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new("GTA Online · Legacy").size(12.0).color(FAINT));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match self.engine.status.clone() {
                            EngineStatus::Running => {
                                if secondary_button(ui, "Stop filtering").clicked() {
                                    self.engine.stop();
                                }
                                ui.add_space(6.0);
                                pill(ui, "Filtering active", GREEN);
                            }
                            EngineStatus::Stopped => {
                                if primary_button(ui, "Start filtering").clicked() {
                                    self.start_engine();
                                }
                                ui.add_space(6.0);
                                pill(ui, "Not filtering", MUTED);
                            }
                            EngineStatus::Failed(_) => {
                                if primary_button(ui, "Retry").clicked() {
                                    self.start_engine();
                                }
                                ui.add_space(6.0);
                                pill(ui, "Driver error", RED);
                            }
                        }
                    });
                });
            });

        egui::TopBottomPanel::top("accent_stripe")
            .exact_height(2.0)
            .show_separator_line(false)
            .frame(Frame::none())
            .show(ctx, |ui| {
                gradient_rect(ui.painter(), ui.max_rect(), PINK, ORANGE, true)
            });
    }

    fn status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(20.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(if cfg!(feature = "demo") {
                            r"C:\Tools\lobbyguard\config.toml".to_string()
                        } else {
                            self.cfg_path.display().to_string()
                        })
                        .size(11.5)
                        .color(FAINT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(11.5)
                                .color(FAINT),
                        );
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        egui::SidePanel::left("sidebar")
            .exact_width(280.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(16.0, 18.0)),
            )
            .show(ctx, |ui| {
                // Scrolls instead of overlapping when the window is short.
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.sidebar_contents(ui, snap));
            });
    }

    fn sidebar_contents(&mut self, ui: &mut Ui, snap: &Snapshot) {
        section_label(ui, "Session mode");
        ui.spacing_mut().item_spacing.y = 4.0;
        for (mode, title, desc) in MODES {
            if mode_card(ui, snap.mode == mode, title, desc).clicked() && snap.mode != mode {
                self.set_mode(mode);
            }
        }
        if snap.mode == Mode::Lock {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(format!("{} player address(es) locked in", snap.members))
                        .size(12.0)
                        .color(MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .link(RichText::new("Re-lock").size(12.0))
                        .on_hover_text("Take a new snapshot of who is in your lobby right now")
                        .clicked()
                    {
                        self.set_mode(Mode::Lock);
                    }
                });
            });
        }
        ui.spacing_mut().item_spacing.y = 8.0;

        ui.add_space(20.0);
        let (players, blocked) = snap.recent_players();
        section_label(ui, "Last 2 minutes");
        ui.columns(2, |c| {
            stat_tile(&mut c[0], "Players", players.to_string(), TEXT);
            stat_tile(
                &mut c[1],
                "Blocked",
                blocked.to_string(),
                if blocked > 0 { RED } else { TEXT },
            );
        });
        ui.add_space(6.0);
        section_label(ui, "Packets since start");
        ui.columns(2, |c| {
            stat_tile(&mut c[0], "Passed", fmt_num(snap.allowed), TEXT);
            stat_tile(&mut c[1], "Dropped", fmt_num(snap.dropped), TEXT);
        });

        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new(format!(
                "{} Rockstar network ranges allowed",
                snap.rockstar_count
            ))
            .size(11.5)
            .color(MUTED),
        );
        ui.label(RichText::new(&snap.rockstar_source).size(11.5).color(FAINT));
    }

    fn notices(&mut self, ui: &mut Ui) {
        match self.engine.status.clone() {
            EngineStatus::Failed(msg) => {
                notice(ui, RED, "The filter isn't running", &msg, false);
                ui.add_space(12.0);
            }
            EngineStatus::Stopped => {
                notice(
                    ui,
                    AMBER,
                    "Filtering is off",
                    "All game traffic passes unfiltered until you press Start filtering.",
                    false,
                );
                ui.add_space(12.0);
            }
            EngineStatus::Running => {}
        }
        if let Some(b) = &self.banner {
            if notice(ui, AMBER, &b.title, &b.body, true) {
                self.banner = None;
            }
            ui.add_space(12.0);
        }
    }

    fn tab_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 26.0;
            for (tab, label) in [
                (Tab::Players, "Players"),
                (Tab::Friends, "Friends"),
                (Tab::Blacklist, "Blacklist"),
                (Tab::Activity, "Activity"),
                (Tab::Settings, "Settings"),
            ] {
                let selected = self.tab == tab;
                let mut text =
                    RichText::new(label)
                        .size(14.0)
                        .color(if selected { TEXT } else { MUTED });
                if selected {
                    text = text.family(semibold());
                }
                let resp = ui
                    .add(
                        egui::Label::new(text)
                            .sense(Sense::click())
                            .selectable(false),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if selected {
                    let r = resp.rect;
                    let bar = Rect::from_min_max(
                        egui::pos2(r.left(), r.bottom() + 6.0),
                        egui::pos2(r.right(), r.bottom() + 8.5),
                    );
                    gradient_rect(ui.painter(), bar, PINK, ORANGE, true);
                }
                if resp.clicked() {
                    self.tab = tab;
                }
            }
        });
        let line_y = ui.cursor().top();
        let x = ui.max_rect().x_range();
        ui.painter().hline(x, line_y, Stroke::new(1.0_f32, BORDER));
    }

    // ── Players ─────────────────────────────────────────────────────────

    fn players_tab(&mut self, ui: &mut Ui, snap: &Snapshot) {
        let filter = self.peer_filter.trim().to_string();
        let rows: Vec<&PeerRow> = snap
            .peers
            .iter()
            .filter(|r| !(self.hide_rockstar && r.kind == PeerKind::Rockstar))
            .filter(|r| filter.is_empty() || r.ip.to_string().contains(&filter))
            .collect();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Players")
                    .family(semibold())
                    .size(18.0)
                    .color(TEXT),
            );
            ui.label(
                RichText::new(rows.len().to_string())
                    .size(13.0)
                    .color(FAINT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    TextEdit::singleline(&mut self.peer_filter)
                        .hint_text("Filter by IP")
                        .desired_width(180.0),
                );
                ui.add_space(8.0);
                ui.checkbox(&mut self.hide_rockstar, "Hide Rockstar servers");
            });
        });
        ui.label(
            RichText::new("Everyone GTA exchanged player traffic with in the last 10 minutes.")
                .size(13.0)
                .color(MUTED),
        );
        ui.add_space(6.0);

        if rows.is_empty() {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "No player traffic yet",
                    "Join a GTA Online session; players show up here as soon as data flows.",
                )
            });
            return;
        }

        let mut action = None;
        ui.push_id("players_table", |ui| {
            card(ui, |ui| {
                TableBuilder::new(ui)
                    .striped(true)
                    .auto_shrink([false, true])
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(92.0))
                    .column(Column::exact(130.0))
                    .column(Column::initial(170.0).at_least(120.0).clip(true))
                    .columns(Column::exact(62.0), 4)
                    .column(Column::exact(52.0))
                    .column(Column::remainder().at_least(170.0))
                    .header(24.0, |mut h| {
                        for t in [
                            "STATUS", "ADDRESS", "TYPE", "IN", "OUT", "DROPPED", "SIZE", "SEEN", "",
                        ] {
                            h.col(|ui| {
                                ui.label(
                                    RichText::new(t)
                                        .size(11.0)
                                        .color(FAINT)
                                        .extra_letter_spacing(0.6),
                                );
                            });
                        }
                    })
                    .body(|mut body| {
                        for r in &rows {
                            body.row(34.0, |mut row| {
                                row.col(|ui| status_cell(ui, r.allowed));
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(r.ip.to_string()).monospace().color(TEXT),
                                    );
                                });
                                row.col(|ui| kind_cell(ui, r));
                                for n in [r.pkts_in, r.pkts_out, r.dropped, r.last_size as u64] {
                                    row.col(|ui| {
                                        ui.label(
                                            RichText::new(fmt_num(n)).monospace().color(TEXT_DIM),
                                        );
                                    });
                                }
                                row.col(|ui| {
                                    ui.label(RichText::new(fmt_ago(r.ago)).color(MUTED));
                                });
                                row.col(|ui| {
                                    if let Some(a) = peer_actions(ui, r) {
                                        action = Some(a);
                                    }
                                });
                            });
                        }
                    });
            });
        });

        match action {
            Some(PeerAction::Pin(ip, pin)) => self.state.lock().unwrap().set_manual(ip, pin),
            Some(PeerAction::Befriend(ip)) => {
                let address = ip.to_string();
                if !self.cfg.friends.iter().any(|f| f.address == address) {
                    self.cfg.friends.push(Friend {
                        name: address.clone(),
                        address,
                    });
                    self.persist();
                    self.state.lock().unwrap().log(
                        LogKind::Info,
                        format!("{ip} added to friends; rename them in the Friends tab"),
                    );
                }
            }
            None => {}
        }
    }

    // ── Friends ─────────────────────────────────────────────────────────

    fn friends_tab(&mut self, ui: &mut Ui, snap: &Snapshot) {
        page_header(
            ui,
            "Friends",
            "Allowed in Friends only and Lock lobby modes. Use an IP, a range such as 203.0.113.0/24, \
             or a hostname (dynamic DNS names are looked up again automatically).",
        );

        let mut add = false;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.new_friend_name)
                        .hint_text("Name")
                        .desired_width(170.0),
                );
                let r = ui.add(
                    TextEdit::singleline(&mut self.new_friend_addr)
                        .hint_text("IP, range or hostname")
                        .desired_width(260.0),
                );
                add |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                add |= primary_button(ui, "Add friend").clicked();
            });
            if let Some(e) = &self.friend_error {
                ui.label(RichText::new(e).size(12.5).color(RED));
            }
        });
        if add {
            self.add_friend();
        }
        ui.add_space(10.0);

        if self.cfg.friends.is_empty() {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "No friends added",
                    "Tip: have a friend join you in Open mode, then use Add friend in the Players tab.",
                )
            });
            return;
        }

        let mut remove = None;
        ui.push_id("friends_table", |ui| {
            card(ui, |ui| {
                TableBuilder::new(ui)
                    .striped(true)
                    .auto_shrink([false, true])
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::initial(180.0).at_least(120.0).clip(true))
                    .column(Column::initial(220.0).at_least(140.0).clip(true))
                    .column(Column::remainder().at_least(160.0).clip(true))
                    .column(Column::exact(84.0))
                    .header(24.0, |mut h| {
                        for t in ["NAME", "ADDRESS", "RESOLVES TO", ""] {
                            h.col(|ui| {
                                ui.label(
                                    RichText::new(t)
                                        .size(11.0)
                                        .color(FAINT)
                                        .extra_letter_spacing(0.6),
                                );
                            });
                        }
                    })
                    .body(|mut body| {
                        for (i, f) in self.cfg.friends.iter().enumerate() {
                            let name = f.display_name();
                            let resolved: Vec<String> = snap
                                .friends
                                .iter()
                                .filter(|(_, n)| *n == name)
                                .map(|(net, _)| net.to_string())
                                .collect();
                            body.row(34.0, |mut row| {
                                row.col(|ui| {
                                    ui.label(RichText::new(&name).color(TEXT));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&f.address).monospace().color(TEXT_DIM));
                                });
                                row.col(|ui| {
                                    if resolved.is_empty() {
                                        ui.label(RichText::new("Not resolved yet").color(AMBER));
                                    } else {
                                        ui.label(
                                            RichText::new(resolved.join(", "))
                                                .monospace()
                                                .color(MUTED),
                                        );
                                    }
                                });
                                row.col(|ui| {
                                    if small_button(ui, "Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                        }
                    });
            });
        });
        if let Some(i) = remove {
            self.cfg.friends.remove(i);
            self.persist();
        }
    }

    fn add_friend(&mut self) {
        let address = self.new_friend_addr.trim().to_string();
        let name = self.new_friend_name.trim().to_string();
        self.friend_error = if address.is_empty() {
            Some("Enter an IP address, range or hostname.".into())
        } else if address.parse::<Ipv4Net>().is_err() && !config::looks_like_hostname(&address) {
            Some(format!(
                "'{address}' isn't a valid IPv4 address, range or hostname."
            ))
        } else if self
            .cfg
            .friends
            .iter()
            .any(|f| f.address.eq_ignore_ascii_case(&address))
        {
            Some("That address is already on your list.".into())
        } else {
            None
        };
        if self.friend_error.is_some() {
            return;
        }
        self.cfg.friends.push(Friend { name, address });
        self.new_friend_name.clear();
        self.new_friend_addr.clear();
        self.persist();
    }

    // ── Blacklist ───────────────────────────────────────────────────────

    fn blacklist_tab(&mut self, ui: &mut Ui) {
        page_header(
            ui,
            "Blacklist",
            "Always blocked, in every mode except Open. To block someone for this session only, \
             use Block in the Players tab.",
        );

        let mut add = false;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut self.new_block)
                        .hint_text("IP or range, e.g. 198.51.100.23")
                        .desired_width(300.0),
                );
                add |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                add |= primary_button(ui, "Add to blacklist").clicked();
            });
            if let Some(e) = &self.block_error {
                ui.label(RichText::new(e).size(12.5).color(RED));
            }
        });
        if add {
            let entry = self.new_block.trim().to_string();
            self.block_error = match entry.parse::<Ipv4Net>() {
                Err(e) => Some(e),
                Ok(_) if self.cfg.blacklist.contains(&entry) => Some("Already blacklisted.".into()),
                Ok(_) => None,
            };
            if self.block_error.is_none() {
                self.cfg.blacklist.push(entry);
                self.new_block.clear();
                self.persist();
            }
        }
        ui.add_space(10.0);

        if self.cfg.blacklist.is_empty() {
            card(ui, |ui| {
                empty_state(
                    ui,
                    "Blacklist is empty",
                    "Addresses you add here are blocked in every mode except Open.",
                )
            });
            return;
        }

        let mut remove = None;
        card(ui, |ui| {
            for (i, entry) in self.cfg.blacklist.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(entry).monospace().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if small_button(ui, "Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = remove {
            self.cfg.blacklist.remove(i);
            self.persist();
        }
    }

    // ── Activity ────────────────────────────────────────────────────────

    fn activity_tab(&mut self, ui: &mut Ui, snap: &Snapshot) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Activity")
                    .family(semibold())
                    .size(18.0)
                    .color(TEXT),
            );
            ui.add_space(12.0);
            for (f, label) in [
                (LogFilter::All, "All"),
                (LogFilter::Blocks, "Blocked"),
                (LogFilter::Allows, "Allowed"),
                (LogFilter::System, "System"),
            ] {
                if chip(ui, label, self.log_filter == f).clicked() {
                    self.log_filter = f;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_button(ui, "Clear").clicked() {
                    self.state.lock().unwrap().log.clear();
                }
            });
        });
        ui.add_space(8.0);

        let filter = self.log_filter;
        let entries: Vec<&LogEntry> = snap
            .log
            .iter()
            .filter(|e| match filter {
                LogFilter::All => true,
                LogFilter::Blocks => e.kind == LogKind::Block,
                LogFilter::Allows => e.kind == LogKind::Allow,
                LogFilter::System => matches!(e.kind, LogKind::Info | LogKind::Warn),
            })
            .collect();

        card(ui, |ui| {
            if entries.is_empty() {
                empty_state(
                    ui,
                    "Nothing here yet",
                    "Mode changes and players being allowed or blocked are listed here.",
                );
                return;
            }
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for e in entries {
                        let (tag, color) = match e.kind {
                            LogKind::Allow => ("ALLOW", GREEN),
                            LogKind::Block => ("BLOCK", RED),
                            LogKind::Info => ("INFO", MUTED),
                            LogKind::Warn => ("WARN", AMBER),
                        };
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(&e.time).monospace().color(FAINT));
                            ui.add_sized(
                                [48.0, 18.0],
                                egui::Label::new(
                                    RichText::new(tag)
                                        .size(11.0)
                                        .family(semibold())
                                        .color(color),
                                ),
                            );
                            ui.add(egui::Label::new(RichText::new(&e.text).color(TEXT_DIM)).wrap());
                        });
                    }
                });
        });
    }

    // ── Settings ────────────────────────────────────────────────────────

    fn settings_tab(&mut self, ui: &mut Ui) {
        let (mut save, mut discard) = (false, false);
        let local_ip = self.local_ip;
        let d = &mut self.settings;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            page_header(ui, "Settings", "Saved to config.toml next to lobbyguard.exe.");

            settings_card(ui, "Network", |ui| {
                setting_row(ui, "Game ports", "UDP ports GTA Online uses for player traffic. Changing them restarts the filter.", |ui| {
                    ui.add(TextEdit::singleline(&mut d.ports).font(TextStyle::Monospace).desired_width(220.0));
                });
                setting_row(
                    ui,
                    "Local network",
                    "Devices in these ranges are never blocked, such as a second PC or console. \
                     One range per line, e.g. 192.168.0.0/16.",
                    |ui| {
                        ui.checkbox(&mut d.allow_lan, "Allow LAN traffic");
                        ui.add_enabled(
                            d.allow_lan,
                            TextEdit::multiline(&mut d.lan_ranges)
                                .font(TextStyle::Monospace)
                                .desired_rows(3)
                                .desired_width(260.0),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if let Some(net) = local_ip.and_then(|ip| Ipv4Net::new(ip, 24)) {
                                if small_button(ui, &format!("Use this PC's network ({net})")).clicked() {
                                    d.lan_ranges = net.to_string();
                                }
                            }
                            if small_button(ui, "All private ranges").clicked() {
                                d.lan_ranges = config::DEFAULT_LAN_RANGES.join("\n");
                            }
                        });
                        if let Some(ip) = local_ip {
                            ui.label(RichText::new(format!("This PC's address: {ip}")).size(12.0).color(FAINT));
                        }
                    },
                );
            });

            settings_card(ui, "Modes", |ui| {
                setting_row(ui, "Start-up mode", "The mode lobbyguard is in when it starts.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (m, title, _) in MODES {
                            if chip(ui, title, d.default_mode == m).clicked() {
                                d.default_mode = m;
                            }
                        }
                    });
                });
                setting_row(ui, "Lock lobby window", "Lock lobby keeps everyone you exchanged traffic with during this many seconds.", |ui| {
                    ui.add(egui::Slider::new(&mut d.lock_window, 10..=300).suffix(" s"));
                });
                setting_row(
                    ui,
                    "Stranger packet sizes",
                    "Payload sizes still let through from unknown players. Leave empty unless you keep getting dropped from sessions.",
                    |ui| {
                        ui.add(
                            TextEdit::singleline(&mut d.sizes)
                                .hint_text("e.g. 12, 18, 63")
                                .font(TextStyle::Monospace)
                                .desired_width(220.0),
                        );
                    },
                );
            });

            settings_card(ui, "Rockstar services", |ui| {
                setting_row(ui, "Automatic updates", "Refresh Rockstar's network ranges from public routing data (RIPEstat) at start-up.", |ui| {
                    ui.checkbox(&mut d.auto_update, "Update on start");
                });
                setting_row(ui, "Network numbers (ASN)", "Rockstar / Take-Two networks to fetch ranges for.", |ui| {
                    ui.add(TextEdit::singleline(&mut d.asns).font(TextStyle::Monospace).desired_width(220.0));
                });
                setting_row(ui, "Extra ranges", "Always allowed, one per line. Add a server here if solo mode drops you to story mode.", |ui| {
                    ui.add(
                        TextEdit::multiline(&mut d.ranges)
                            .font(TextStyle::Monospace)
                            .desired_rows(6)
                            .desired_width(260.0),
                    );
                });
            });

            settings_card(ui, "Friends", |ui| {
                setting_row(ui, "Hostname refresh", "How often friends given as hostnames are looked up again.", |ui| {
                    ui.add(egui::Slider::new(&mut d.resolve_interval, 60..=3600).suffix(" s"));
                });
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                save = primary_button(ui, "Save changes").clicked();
                discard = secondary_button(ui, "Discard").clicked();
                ui.add_space(8.0);
                if let Some(e) = &d.error {
                    ui.label(RichText::new(e).color(RED));
                } else if d.saved_at.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    ui.label(RichText::new("Saved").color(GREEN));
                }
            });
            ui.add_space(12.0);
        });

        if discard {
            self.settings = SettingsDraft::from_config(&self.cfg);
        }
        if save {
            match self.settings.build(&self.cfg) {
                Ok(new) => {
                    let ports_changed = new.ports != self.cfg.ports;
                    self.cfg = new;
                    self.persist();
                    if ports_changed && self.engine.is_running() {
                        self.start_engine();
                    }
                    self.settings = SettingsDraft::from_config(&self.cfg);
                    self.settings.saved_at = Some(Instant::now());
                }
                Err(e) => self.settings.error = Some(e),
            }
        }
    }
}

impl eframe::App for GuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Live data: redraw a few times per second even without input.
        ctx.request_repaint_after(Duration::from_millis(250));

        let snap = self.snapshot();
        self.top_bar(ctx);
        self.status_bar(ctx);
        self.sidebar(ctx, &snap);
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(24.0, 18.0)),
            )
            .show(ctx, |ui| {
                self.notices(ui);
                self.tab_bar(ui);
                ui.add_space(16.0);
                match self.tab {
                    Tab::Players => self.players_tab(ui, &snap),
                    Tab::Friends => self.friends_tab(ui, &snap),
                    Tab::Blacklist => self.blacklist_tab(ui),
                    Tab::Activity => self.activity_tab(ui, &snap),
                    Tab::Settings => self.settings_tab(ui),
                }
            });
    }
}

// ── Small pieces ────────────────────────────────────────────────────────

fn status_cell(ui: &mut Ui, allowed: Option<bool>) {
    let (color, text) = match allowed {
        Some(true) => (GREEN, "Allowed"),
        Some(false) => (RED, "Blocked"),
        None => (FAINT, "Pending"),
    };
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
    ui.label(RichText::new(text).color(color));
}

fn kind_cell(ui: &mut Ui, r: &PeerRow) {
    let (text, color) = match &r.kind {
        PeerKind::Rockstar => ("Rockstar service".to_string(), CYAN),
        PeerKind::Friend(n) => (format!("Friend · {n}"), ORANGE),
        PeerKind::Member => ("Lobby member".to_string(), TEXT),
        PeerKind::Lan => ("Local network".to_string(), MUTED),
        PeerKind::Player => ("Player".to_string(), TEXT_DIM),
    };
    ui.label(RichText::new(text).color(color));
    if let Some(pin) = r.manual {
        ui.label(
            RichText::new(if pin { "pinned allow" } else { "pinned block" })
                .size(11.0)
                .color(FAINT),
        );
    }
}

fn peer_actions(ui: &mut Ui, r: &PeerRow) -> Option<PeerAction> {
    ui.spacing_mut().item_spacing.x = 6.0;
    if r.manual.is_some() {
        return small_button(ui, "Unpin")
            .clicked()
            .then_some(PeerAction::Pin(r.ip, None));
    }
    let mut action = None;
    if r.kind != PeerKind::Rockstar
        && r.allowed != Some(false)
        && small_button(ui, "Block").clicked()
    {
        action = Some(PeerAction::Pin(r.ip, Some(false)));
    }
    if r.allowed == Some(false) && small_button(ui, "Allow").clicked() {
        action = Some(PeerAction::Pin(r.ip, Some(true)));
    }
    if matches!(r.kind, PeerKind::Player | PeerKind::Member)
        && small_button(ui, "Add friend").clicked()
    {
        action = Some(PeerAction::Befriend(r.ip));
    }
    action
}

fn settings_card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        ui.label(
            RichText::new(title)
                .family(semibold())
                .size(15.0)
                .color(TEXT),
        );
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 14.0;
        add(ui);
    });
    ui.add_space(10.0);
}

fn setting_row(ui: &mut Ui, title: &str, help: &str, add: impl FnOnce(&mut Ui)) {
    const LABEL_W: f32 = 280.0;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(LABEL_W, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(LABEL_W);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).color(TEXT));
            ui.label(RichText::new(help).size(12.0).color(MUTED));
        });
        ui.add_space(20.0);
        ui.vertical(add);
    });
}

struct SettingsDraft {
    ports: String,
    default_mode: Mode,
    allow_lan: bool,
    lan_ranges: String,
    auto_update: bool,
    asns: String,
    ranges: String,
    lock_window: u64,
    resolve_interval: u64,
    sizes: String,
    error: Option<String>,
    saved_at: Option<Instant>,
}

impl SettingsDraft {
    fn from_config(c: &Config) -> Self {
        Self {
            ports: join(&c.ports),
            default_mode: c.default_mode,
            allow_lan: c.allow_lan,
            lan_ranges: c.lan_ranges.join("\n"),
            auto_update: c.rockstar.auto_update,
            asns: join(&c.rockstar.asns),
            ranges: c.rockstar.ranges.join("\n"),
            lock_window: c.advanced.lock_window_secs,
            resolve_interval: c.advanced.resolve_interval_secs,
            sizes: join(&c.advanced.stranger_allowed_payload_sizes),
            error: None,
            saved_at: None,
        }
    }

    /// Validates the form and returns the new config (friends and blacklist
    /// are taken from `base`, they're edited in their own tabs).
    fn build(&self, base: &Config) -> Result<Config, String> {
        let ports: Vec<u16> = parse_list(&self.ports, "port")?;
        if ports.is_empty() || ports.contains(&0) {
            return Err("Enter at least one game port between 1 and 65535.".into());
        }
        let asns: Vec<u32> = parse_list(
            &self.asns.to_ascii_uppercase().replace("AS", " "),
            "AS number",
        )?;
        let sizes: Vec<usize> = parse_list(&self.sizes, "packet size")?;
        let ranges: Vec<String> = split_list(&self.ranges).map(String::from).collect();
        for r in &ranges {
            r.parse::<Ipv4Net>()
                .map_err(|e| format!("Extra ranges: {e}"))?;
        }
        let lan_ranges: Vec<String> = split_list(&self.lan_ranges).map(String::from).collect();
        for r in &lan_ranges {
            r.parse::<Ipv4Net>()
                .map_err(|e| format!("Local network: {e}"))?;
        }
        if self.allow_lan && lan_ranges.is_empty() {
            return Err(
                "Enter at least one local network range, or turn off Allow LAN traffic.".into(),
            );
        }

        let mut c = base.clone();
        c.ports = ports;
        c.default_mode = self.default_mode;
        c.allow_lan = self.allow_lan;
        c.lan_ranges = lan_ranges;
        c.rockstar.auto_update = self.auto_update;
        c.rockstar.asns = asns;
        c.rockstar.ranges = ranges;
        c.advanced.lock_window_secs = self.lock_window;
        c.advanced.resolve_interval_secs = self.resolve_interval;
        c.advanced.stranger_allowed_payload_sizes = sizes;
        Ok(c)
    }
}

/// The address Windows would use to reach the internet, i.e. this PC's LAN
/// address. `connect` on a UDP socket only picks a route; nothing is sent.
fn detect_local_ipv4() -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?; // TEST-NET-1, never actually contacted
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

fn split_list(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
}

fn parse_list<T: FromStr>(s: &str, what: &str) -> Result<Vec<T>, String> {
    split_list(s)
        .map(|t| {
            t.parse::<T>()
                .map_err(|_| format!("'{t}' is not a valid {what}."))
        })
        .collect()
}

fn join<T: ToString>(v: &[T]) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn fmt_ago(d: Duration) -> String {
    match d.as_secs() {
        0..=1 => "now".into(),
        s @ 2..=59 => format!("{s}s"),
        s => format!("{}m", s / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formatting() {
        assert_eq!(fmt_num(0), "0");
        assert_eq!(fmt_num(999), "999");
        assert_eq!(fmt_num(1000), "1,000");
        assert_eq!(fmt_num(1234567), "1,234,567");
        assert_eq!(fmt_ago(Duration::from_secs(1)), "now");
        assert_eq!(fmt_ago(Duration::from_secs(42)), "42s");
        assert_eq!(fmt_ago(Duration::from_secs(185)), "3m");
    }

    #[test]
    fn lan_range_settings() {
        let base = Config::default();
        let mut d = SettingsDraft::from_config(&base);
        d.lan_ranges = "192.168.0.0/16".into();
        assert_eq!(d.build(&base).unwrap().lan_ranges, vec!["192.168.0.0/16"]);

        d.lan_ranges = "192.168.0.0/33".into();
        assert!(d.build(&base).unwrap_err().starts_with("Local network"));

        d.lan_ranges = String::new();
        assert!(d.build(&base).is_err(), "LAN allowed but no range given");
        d.allow_lan = false;
        assert!(d.build(&base).unwrap().lan_ranges.is_empty());
    }

    #[test]
    fn settings_validation() {
        let base = Config::default();
        let mut d = SettingsDraft::from_config(&base);
        assert_eq!(d.build(&base).unwrap(), base);

        d.ports = "6672, 6673".into();
        d.asns = "AS46555 as202021".into();
        d.sizes = "12 18".into();
        let c = d.build(&base).unwrap();
        assert_eq!(c.ports, vec![6672, 6673]);
        assert_eq!(c.rockstar.asns, vec![46555, 202021]);
        assert_eq!(c.advanced.stranger_allowed_payload_sizes, vec![12, 18]);

        d.ports = "".into();
        assert!(d.build(&base).is_err());
        d.ports = "6672".into();
        d.ranges = "not-a-range".into();
        assert!(d.build(&base).is_err());
    }
}
