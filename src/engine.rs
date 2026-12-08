//! The filtering engine: owns the WinDivert handle and the packet thread,
//! plus the small background services (Rockstar range refresh, friend DNS).

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Instant,
};

use crate::{
    bundled, config, packet, ranges,
    state::{LogKind, State},
    windivert::{self, WinDivert},
};

pub type Shared = Arc<Mutex<State>>;

#[derive(Clone, Debug)]
pub enum EngineStatus {
    Stopped,
    Running,
    Failed(String),
}

pub struct Engine {
    state: Shared,
    wd: Option<Arc<WinDivert>>,
    worker: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
    pub status: EngineStatus,
}

impl Engine {
    pub fn new(state: Shared) -> Self {
        Self {
            state,
            wd: None,
            worker: None,
            running: Arc::new(AtomicBool::new(false)),
            status: EngineStatus::Stopped,
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.status, EngineStatus::Running)
    }

    /// (Re)starts filtering on the given ports. Errors end up in `status`.
    /// `exe_dir` is where lobbyguard.exe lives; the bundled WinDivert files
    /// are unpacked next to it.
    pub fn start(&mut self, exe_dir: &Path, ports: &[u16]) {
        self.stop();
        let dll_dir = match bundled::prepare(exe_dir) {
            Ok(dir) => dir,
            Err(e) => {
                self.fail(format!(
                    "Could not unpack the WinDivert driver next to lobbyguard.exe: {e}. \
                     If your antivirus removed it, allow lobbyguard's folder and press Retry."
                ));
                return;
            }
        };
        if !is_admin() {
            self.fail("Administrator rights are required. Close lobbyguard and start it again, accepting the Windows prompt.".into());
            return;
        }
        match WinDivert::open(&dll_dir, &windivert::filter_for_ports(ports)) {
            Ok(wd) => {
                let wd = Arc::new(wd);
                let running = Arc::new(AtomicBool::new(true));
                let (w, s, r) = (wd.clone(), self.state.clone(), running.clone());
                self.worker = Some(thread::spawn(move || packet_loop(&w, &s, &r)));
                self.wd = Some(wd);
                self.running = running;
                self.status = EngineStatus::Running;
                let ports: Vec<String> = ports.iter().map(|p| p.to_string()).collect();
                self.state.lock().unwrap().log(
                    LogKind::Info,
                    format!("Filtering started on UDP port {}", ports.join(", ")),
                );
            }
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    /// Stops filtering. All traffic flows normally afterwards.
    pub fn stop(&mut self) {
        if let Some(wd) = self.wd.take() {
            self.running.store(false, Ordering::SeqCst);
            wd.shutdown();
            if let Some(t) = self.worker.take() {
                let _ = t.join();
            }
            // Last Arc dropped here -> WinDivertClose.
            drop(wd);
            self.state.lock().unwrap().log(
                LogKind::Info,
                "Filtering stopped; all traffic passes normally",
            );
        }
        if self.is_running() {
            self.status = EngineStatus::Stopped;
        }
    }

    fn fail(&mut self, msg: String) {
        self.state.lock().unwrap().log(LogKind::Warn, msg.clone());
        self.status = EngineStatus::Failed(msg);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn packet_loop(wd: &WinDivert, state: &Mutex<State>, running: &AtomicBool) {
    let mut buf = vec![0u8; windivert::MTU_MAX];
    let mut addr = windivert::Address::zeroed();
    let mut send_errors = 0u32;

    while running.load(Ordering::Relaxed) {
        let n = match wd.recv(&mut buf, &mut addr) {
            Ok(n) => n,
            Err(e) => {
                if !running.load(Ordering::Relaxed)
                    || e.raw_os_error() == Some(windivert::ERROR_NO_DATA)
                {
                    break;
                }
                state
                    .lock()
                    .unwrap()
                    .log(LogKind::Warn, format!("Receive error: {e}"));
                continue;
            }
        };
        let pkt = &buf[..n];

        let allow = match packet::parse_udp_v4(pkt) {
            // Anything we can't parse is passed through untouched.
            None => true,
            Some(p) => {
                let outbound = addr.outbound();
                let remote = if outbound { p.dst } else { p.src };
                state
                    .lock()
                    .unwrap()
                    .handle(remote, outbound, p.payload_len, Instant::now())
                    .allow
            }
        };

        if allow {
            if let Err(e) = wd.send(pkt, &addr) {
                send_errors += 1;
                if send_errors <= 5 {
                    state
                        .lock()
                        .unwrap()
                        .log(LogKind::Warn, format!("Re-inject failed: {e}"));
                }
            }
        }
    }
}

pub fn spawn_range_updater(state: Shared, asns: Vec<u32>, cache: PathBuf) {
    thread::spawn(move || {
        let result = ranges::refresh(&asns, &cache);
        let mut st = state.lock().unwrap();
        match result {
            Ok((live, src)) => {
                let n = live.len();
                let src = match src {
                    ranges::Source::Live => "updated from RIPEstat",
                    ranges::Source::Cache => "from cache (RIPEstat unreachable)",
                };
                st.set_live_rockstar(live, src);
                st.log(
                    LogKind::Info,
                    format!("Rockstar network ranges {src}: {n} prefixes"),
                );
            }
            Err(e) => st.log(
                LogKind::Warn,
                format!("Rockstar range update failed, using built-in list: {e:#}"),
            ),
        }
    });
}

/// Looks up hostname friends without holding the state lock.
pub fn resolve_friends_async(state: Shared, report: bool) {
    thread::spawn(move || resolve_friends_now(&state, report));
}

fn resolve_friends_now(state: &Mutex<State>, report: bool) {
    let specs = state.lock().unwrap().friend_specs.clone();
    if !config::has_hostnames(&specs) {
        return;
    }
    let mut warnings = Vec::new();
    let resolved = config::resolve_friends(&specs, true, &mut warnings);
    let mut st = state.lock().unwrap();
    // The list may have been edited while we were resolving.
    if st.friend_specs == specs {
        st.policy.friends = resolved;
    }
    if report {
        for w in warnings {
            st.log(LogKind::Warn, w);
        }
    }
}

/// Re-resolves hostname friends periodically (dynamic DNS).
pub fn spawn_friend_resolver(state: Shared) {
    thread::spawn(move || loop {
        let interval = state.lock().unwrap().resolve_interval;
        thread::sleep(interval);
        resolve_friends_now(&state, false);
    });
}

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}
