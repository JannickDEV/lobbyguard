//! Sample session for README screenshots, built only with `--features demo`.
//!
//! The window runs as usual but never opens the driver; instead the state is
//! filled with made-up players. Every address comes from the IPv4 ranges
//! reserved for documentation (RFC 5737), so no real person appears.

use std::{
    net::Ipv4Addr,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    config::{self, Config, Friend},
    engine::Shared,
    policy::Mode,
};

/// Writes the demo config to a temporary folder and returns its path.
pub fn config_path() -> PathBuf {
    let dir = std::env::temp_dir().join("lobbyguard-demo");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("config.toml");
    let cfg = Config {
        default_mode: Mode::Whitelist,
        lan_ranges: vec!["192.168.0.0/16".into()],
        blacklist: vec!["203.0.113.66".into()],
        friends: vec![
            Friend {
                name: "Alex".into(),
                address: "198.51.100.24".into(),
            },
            Friend {
                name: "Mia".into(),
                address: "198.51.100.87".into(),
            },
            Friend {
                name: "Jonas".into(),
                address: "198.51.100.0/28".into(),
            },
        ],
        ..Config::default()
    };
    let _ = config::save(&path, &cfg);
    path
}

/// Feeds a made-up session through the real decision logic.
pub fn seed(state: &Shared) {
    let now = Instant::now();
    let mut st = state.lock().unwrap();
    // (address, packets in, packets out, typical size, seconds since last packet)
    let peers: &[(&str, u64, u64, usize, u64)] = &[
        ("198.51.100.24", 3184, 3021, 412, 0),
        ("198.51.100.87", 2410, 2388, 236, 1),
        ("198.51.100.9", 978, 1012, 188, 4),
        ("203.0.113.14", 46, 3, 172, 2),
        ("192.0.2.77", 31, 2, 210, 6),
        ("203.0.113.129", 22, 1, 156, 13),
        ("192.0.2.203", 18, 1, 188, 38),
        ("203.0.113.66", 12, 1, 140, 71),
        ("192.0.2.150", 9, 0, 98, 154),
        ("185.56.64.12", 640, 655, 64, 0),
    ];
    st.set_manual("192.0.2.203".parse().unwrap(), Some(false));
    for &(ip, pkts_in, pkts_out, size, ago) in peers {
        let ip: Ipv4Addr = ip.parse().unwrap();
        let at = now.checked_sub(Duration::from_secs(ago)).unwrap_or(now);
        for i in 0..pkts_in.max(pkts_out) {
            let jitter = (i as usize * 37) % 48;
            if i < pkts_in {
                st.handle(ip, false, size + jitter, at);
            }
            if i < pkts_out {
                st.handle(ip, true, size + jitter / 2, at);
            }
        }
    }
}
