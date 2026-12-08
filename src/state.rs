//! Shared runtime state: the policy, what we've seen of each peer, and the
//! activity log. The packet thread and the window both lock this.

use std::{
    collections::{HashMap, VecDeque},
    net::Ipv4Addr,
    time::{Duration, Instant},
};

use crate::{
    cidr::{self, Ipv4Net},
    config::{self, Config, Friend},
    policy::{Mode, Policy, Verdict},
};

const LOG_CAP: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    Allow,
    Block,
    Info,
    Warn,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    /// Local wall-clock time, "HH:MM:SS".
    pub time: String,
    pub kind: LogKind,
    pub text: String,
}

pub struct Peer {
    pub last_seen: Instant,
    pub pkts_in: u64,
    pub pkts_out: u64,
    pub dropped: u64,
    pub last_size: usize,
    pub last_allow: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeerKind {
    Rockstar,
    Friend(String),
    Member,
    Lan,
    Player,
}

/// A copy of one peer's data for display.
#[derive(Clone, Debug)]
pub struct PeerRow {
    pub ip: Ipv4Addr,
    pub allowed: Option<bool>,
    /// Some(true) = pinned allow, Some(false) = pinned block.
    pub manual: Option<bool>,
    pub kind: PeerKind,
    pub pkts_in: u64,
    pub pkts_out: u64,
    pub dropped: u64,
    pub last_size: usize,
    pub ago: Duration,
}

pub struct State {
    pub policy: Policy,
    pub peers: HashMap<Ipv4Addr, Peer>,
    pub allowed: u64,
    pub dropped: u64,
    pub log: VecDeque<LogEntry>,
    pub rockstar_source: String,
    pub friend_specs: Vec<Friend>,
    pub resolve_interval: Duration,
    rockstar_cfg: Vec<Ipv4Net>,
    rockstar_live: Vec<Ipv4Net>,
    lock_window: Duration,
}

impl State {
    pub fn new(cfg: &Config, mode: Mode) -> Self {
        let mut s = Self {
            policy: Policy {
                mode,
                ..Default::default()
            },
            peers: HashMap::new(),
            allowed: 0,
            dropped: 0,
            log: VecDeque::new(),
            rockstar_source: "built-in list".into(),
            friend_specs: vec![],
            resolve_interval: Duration::from_secs(300),
            rockstar_cfg: vec![],
            rockstar_live: vec![],
            lock_window: Duration::ZERO,
        };
        s.apply_config(cfg);
        s.log(
            LogKind::Info,
            format!("Started in {} mode", mode_title(mode)),
        );
        s
    }

    pub fn log(&mut self, kind: LogKind, text: impl Into<String>) {
        if self.log.len() >= LOG_CAP {
            self.log.pop_front();
        }
        self.log.push_back(LogEntry {
            time: local_time(),
            kind,
            text: text.into(),
        });
    }

    /// (Re)applies everything config.toml controls. Mode, lobby snapshot and
    /// pinned allow/block entries are kept. Friends given as hostnames are
    /// filled in later by a background DNS lookup, so this never blocks.
    pub fn apply_config(&mut self, cfg: &Config) {
        let mut warnings = Vec::new();
        self.rockstar_cfg =
            config::parse_nets(&cfg.rockstar.ranges, "Rockstar range", &mut warnings);
        self.policy.rockstar = cidr::merge(&self.rockstar_cfg, &self.rockstar_live);
        self.policy.blacklist = config::parse_nets(&cfg.blacklist, "blacklist", &mut warnings);
        self.policy.allow_lan = cfg.allow_lan;
        self.policy.lan = config::parse_nets(&cfg.lan_ranges, "LAN range", &mut warnings);
        self.policy.stranger_sizes = cfg
            .advanced
            .stranger_allowed_payload_sizes
            .iter()
            .copied()
            .collect();
        self.lock_window = Duration::from_secs(cfg.advanced.lock_window_secs);
        self.resolve_interval = Duration::from_secs(cfg.advanced.resolve_interval_secs.max(30));

        // Keep already-resolved hostname friends until the next lookup finishes.
        let mut friends = config::resolve_friends(&cfg.friends, false, &mut warnings);
        for f in &cfg.friends {
            if f.address.parse::<Ipv4Net>().is_err() {
                let name = f.display_name();
                friends.extend(
                    self.policy
                        .friends
                        .iter()
                        .filter(|(_, n)| *n == name)
                        .cloned(),
                );
            }
        }
        self.policy.friends = friends;
        self.friend_specs = cfg.friends.clone();

        for w in warnings {
            self.log(LogKind::Warn, w);
        }
    }

    pub fn set_live_rockstar(&mut self, live: Vec<Ipv4Net>, source: &str) {
        self.rockstar_live = live;
        self.policy.rockstar = cidr::merge(&self.rockstar_cfg, &self.rockstar_live);
        self.rockstar_source = source.into();
    }

    /// Records a packet and returns the verdict. Logs when a peer's
    /// allowed/blocked status changes.
    pub fn handle(
        &mut self,
        remote: Ipv4Addr,
        outbound: bool,
        size: usize,
        now: Instant,
    ) -> Verdict {
        let v = self.policy.decide(remote, size);
        if v.allow {
            self.allowed += 1;
        } else {
            self.dropped += 1;
        }
        let peer = self.peers.entry(remote).or_insert(Peer {
            last_seen: now,
            pkts_in: 0,
            pkts_out: 0,
            dropped: 0,
            last_size: 0,
            last_allow: None,
        });
        peer.last_seen = now;
        peer.last_size = size;
        if outbound {
            peer.pkts_out += 1;
        } else {
            peer.pkts_in += 1;
        }
        if !v.allow {
            peer.dropped += 1;
        }
        let changed = peer.last_allow != Some(v.allow);
        peer.last_allow = Some(v.allow);

        if changed {
            let name = self
                .policy
                .friend_name(remote)
                .map(|n| format!(" ({n})"))
                .unwrap_or_default();
            let kind = if v.allow {
                LogKind::Allow
            } else {
                LogKind::Block
            };
            self.log(kind, format!("{remote}  {}{name}", v.reason.label()));
        }
        v
    }

    /// Switches mode. Entering lock mode snapshots everyone we were
    /// exchanging allowed traffic with during the lock window.
    pub fn set_mode(&mut self, mode: Mode, now: Instant) {
        self.policy.mode = mode;
        for p in self.peers.values_mut() {
            p.last_allow = None;
        }
        if mode == Mode::Lock {
            let members: Vec<Ipv4Addr> = self
                .peers
                .iter()
                .filter(|(ip, p)| {
                    now.duration_since(p.last_seen) <= self.lock_window
                        && p.pkts_in > p.dropped
                        && !self.policy.is_rockstar(**ip)
                })
                .map(|(ip, _)| *ip)
                .collect();
            self.policy.members = members.into_iter().collect();
            let n = self.policy.members.len();
            self.log(
                LogKind::Info,
                format!("Lobby locked with {n} player address(es); newcomers are blocked"),
            );
        } else {
            self.log(
                LogKind::Info,
                format!("Switched to {} mode", mode_title(mode)),
            );
        }
    }

    /// Pins an IP to always-allow (true), always-block (false) or clears the pin.
    pub fn set_manual(&mut self, ip: Ipv4Addr, pin: Option<bool>) {
        self.policy.manual_allow.remove(&ip);
        self.policy.manual_block.remove(&ip);
        let text = match pin {
            Some(true) => {
                self.policy.manual_allow.insert(ip);
                format!("{ip} pinned: always allowed")
            }
            Some(false) => {
                self.policy.manual_block.insert(ip);
                format!("{ip} pinned: always blocked")
            }
            None => format!("{ip} pin removed"),
        };
        if let Some(p) = self.peers.get_mut(&ip) {
            p.last_allow = None;
        }
        self.log(LogKind::Info, text);
    }

    /// Peers seen in the last 10 minutes, most recent first.
    pub fn peer_rows(&self, now: Instant) -> Vec<PeerRow> {
        let mut rows: Vec<PeerRow> = self
            .peers
            .iter()
            .filter(|(_, p)| now.duration_since(p.last_seen) < Duration::from_secs(600))
            .map(|(ip, p)| PeerRow {
                ip: *ip,
                allowed: p.last_allow,
                manual: if self.policy.manual_allow.contains(ip) {
                    Some(true)
                } else if self.policy.manual_block.contains(ip) {
                    Some(false)
                } else {
                    None
                },
                kind: self.kind_of(*ip),
                pkts_in: p.pkts_in,
                pkts_out: p.pkts_out,
                dropped: p.dropped,
                last_size: p.last_size,
                ago: now.duration_since(p.last_seen),
            })
            .collect();
        rows.sort_by_key(|r| r.ago);
        rows
    }

    fn kind_of(&self, ip: Ipv4Addr) -> PeerKind {
        if self.policy.is_rockstar(ip) {
            PeerKind::Rockstar
        } else if let Some(n) = self.policy.friend_name(ip) {
            PeerKind::Friend(n.to_string())
        } else if self.policy.members.contains(&ip) {
            PeerKind::Member
        } else if self.policy.is_lan(ip) {
            PeerKind::Lan
        } else {
            PeerKind::Player
        }
    }
}

pub fn mode_title(mode: Mode) -> &'static str {
    match mode {
        Mode::Open => "Open",
        Mode::Solo => "Solo",
        Mode::Whitelist => "Friends only",
        Mode::Lock => "Lock lobby",
        Mode::Blacklist => "Blacklist",
    }
}

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(st: *mut SystemTime);
}

fn local_time() -> String {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    fn last(s: &State) -> &LogEntry {
        s.log.back().unwrap()
    }

    #[test]
    fn logs_only_on_status_change() {
        let mut s = State::new(&Config::default(), Mode::Solo);
        let now = Instant::now();
        assert!(!s.handle(ip("8.8.8.8"), false, 100, now).allow);
        assert_eq!(last(&s).kind, LogKind::Block);
        let n = s.log.len();
        s.handle(ip("8.8.8.8"), false, 100, now);
        assert_eq!(s.log.len(), n);
        s.set_mode(Mode::Open, now);
        s.handle(ip("8.8.8.8"), false, 100, now);
        assert_eq!(last(&s).kind, LogKind::Allow);
    }

    #[test]
    fn lock_snapshots_recent_allowed_players() {
        let mut s = State::new(&Config::default(), Mode::Open);
        let now = Instant::now();
        s.handle(ip("1.1.1.1"), false, 100, now); // player in lobby
        s.handle(ip("192.81.241.5"), false, 100, now); // Rockstar: not a "member"
        s.handle(ip("2.2.2.2"), true, 100, now); // we only sent to them, they never answered
        s.set_mode(Mode::Lock, now);
        assert_eq!(s.policy.members.len(), 1);
        assert!(s.handle(ip("1.1.1.1"), false, 100, now).allow);
        assert!(!s.handle(ip("3.3.3.3"), false, 100, now).allow);
        assert!(s.handle(ip("192.81.241.5"), false, 100, now).allow);
    }

    #[test]
    fn blocked_players_are_not_locked_in() {
        let mut s = State::new(&Config::default(), Mode::Solo);
        let now = Instant::now();
        s.handle(ip("1.1.1.1"), false, 100, now);
        s.set_mode(Mode::Lock, now);
        assert!(s.policy.members.is_empty());
    }

    #[test]
    fn pins_and_rows() {
        let mut s = State::new(&Config::default(), Mode::Solo);
        let now = Instant::now();
        s.handle(ip("8.8.8.8"), false, 100, now);
        s.set_manual(ip("8.8.8.8"), Some(true));
        assert!(s.handle(ip("8.8.8.8"), false, 100, now).allow);
        let rows = s.peer_rows(now);
        assert_eq!(rows[0].manual, Some(true));
        assert_eq!(rows[0].kind, PeerKind::Player);
        s.set_manual(ip("8.8.8.8"), None);
        assert!(!s.handle(ip("8.8.8.8"), false, 100, now).allow);
    }

    #[test]
    fn log_is_capped() {
        let mut s = State::new(&Config::default(), Mode::Solo);
        for i in 0..(LOG_CAP + 50) {
            s.log(LogKind::Info, i.to_string());
        }
        assert_eq!(s.log.len(), LOG_CAP);
    }
}
