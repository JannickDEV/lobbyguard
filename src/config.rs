//! config.toml: loading, saving, defaults and turning strings into ranges.

use std::{
    fs,
    net::{SocketAddr, ToSocketAddrs},
    path::Path,
};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::{cidr::Ipv4Net, policy::Mode};

/// Prefixes announced by AS46555 (RSOE-NA, Take-Two) and AS202021
/// (RSOE-EU, Take-Two), checked against RIPEstat in Dec 2026.
pub const DEFAULT_ROCKSTAR_RANGES: &[&str] = &[
    "104.255.104.0/22",
    "164.153.136.0/22",
    "185.56.64.0/22",
    "192.81.240.0/21",
    "198.133.210.0/24",
];
pub const DEFAULT_ASNS: &[u32] = &[46555, 202021];

/// The private (RFC 1918) ranges. Users narrow this to their own network,
/// e.g. just 192.168.0.0/16, in Settings.
pub const DEFAULT_LAN_RANGES: &[&str] = &["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub ports: Vec<u16>,
    pub default_mode: Mode,
    pub allow_lan: bool,
    /// What counts as "your local network" when `allow_lan` is on.
    pub lan_ranges: Vec<String>,
    pub blacklist: Vec<String>,
    pub rockstar: RockstarCfg,
    pub friends: Vec<Friend>,
    pub advanced: Advanced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RockstarCfg {
    pub auto_update: bool,
    pub asns: Vec<u32>,
    pub ranges: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Friend {
    #[serde(default)]
    pub name: String,
    /// IPv4, CIDR or hostname (e.g. a dynamic-DNS name).
    pub address: String,
}

impl Friend {
    pub fn display_name(&self) -> String {
        if self.name.trim().is_empty() {
            self.address.clone()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Advanced {
    pub lock_window_secs: u64,
    pub resolve_interval_secs: u64,
    pub stranger_allowed_payload_sizes: Vec<usize>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ports: vec![6672],
            default_mode: Mode::Solo,
            allow_lan: true,
            lan_ranges: DEFAULT_LAN_RANGES.iter().map(|s| s.to_string()).collect(),
            blacklist: vec![],
            rockstar: RockstarCfg::default(),
            friends: vec![],
            advanced: Advanced::default(),
        }
    }
}

impl Default for RockstarCfg {
    fn default() -> Self {
        Self {
            auto_update: true,
            asns: DEFAULT_ASNS.to_vec(),
            ranges: DEFAULT_ROCKSTAR_RANGES
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

impl Default for Advanced {
    fn default() -> Self {
        Self {
            lock_window_secs: 60,
            resolve_interval_secs: 300,
            stranger_allowed_payload_sizes: vec![],
        }
    }
}

/// Written on first start so hand-editing the file is self-explanatory.
pub const TEMPLATE: &str = r#"# lobbyguard configuration. Everything here can also be changed in the app.

# UDP ports GTA Online uses for player-to-player traffic.
ports = [6672]

# Mode at startup: "open", "solo", "whitelist", "lock" or "blacklist".
default_mode = "solo"

# Never block devices on your own network.
allow_lan = true
# What your local network is. Narrow this to your own, e.g. ["192.168.0.0/16"]
# or ["192.168.178.0/24"] for a typical FRITZ!Box.
lan_ranges = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]

# IPs or CIDR ranges that are always blocked.
blacklist = []

# Rockstar / Take-Two infrastructure is never blocked. Without this you get
# kicked to story mode or stuck on loading screens.
[rockstar]
# Refresh the ranges from RIPEstat (public BGP data) on startup.
auto_update = true
asns = [46555, 202021]
ranges = [
  "104.255.104.0/22",
  "164.153.136.0/22",
  "185.56.64.0/22",
  "192.81.240.0/21",
  "198.133.210.0/24",
]

# One block per friend. `address` can be an IP, a CIDR range or a hostname.
# [[friends]]
# name = "Alice"
# address = "203.0.113.7"

[advanced]
lock_window_secs = 60
resolve_interval_secs = 300
stranger_allowed_payload_sizes = []
"#;

const SAVED_HEADER: &str = "# lobbyguard configuration (saved by the app).\n\
# Hand edits are fine; they are picked up on the next start.\n\n";

pub fn write_default(path: &Path) -> Result<()> {
    fs::write(path, TEMPLATE).with_context(|| format!("writing {}", path.display()))
}

pub fn save(path: &Path, cfg: &Config) -> Result<()> {
    let body = toml::to_string_pretty(cfg).context("serialising settings")?;
    // Write to a temp file first so a crash can't leave a half-written config.
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, format!("{SAVED_HEADER}{body}"))
        .with_context(|| format!("writing {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))
}

pub fn load(path: &Path) -> Result<Config> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let cfg: Config =
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    if cfg.ports.is_empty() {
        bail!("`ports` in {} must list at least one port", path.display());
    }
    Ok(cfg)
}

/// Parses a list of IP/CIDR strings, skipping (and reporting) bad entries.
pub fn parse_nets(list: &[String], what: &str, warnings: &mut Vec<String>) -> Vec<Ipv4Net> {
    list.iter()
        .filter_map(|s| match s.parse() {
            Ok(n) => Some(n),
            Err(e) => {
                warnings.push(format!("Ignoring {what} entry: {e}"));
                None
            }
        })
        .collect()
}

pub fn has_hostnames(friends: &[Friend]) -> bool {
    friends
        .iter()
        .any(|f| f.address.parse::<Ipv4Net>().is_err())
}

/// Turns the friends list into ranges. With `dns` false, hostname entries
/// are skipped silently (used where blocking on DNS isn't acceptable).
pub fn resolve_friends(
    friends: &[Friend],
    dns: bool,
    warnings: &mut Vec<String>,
) -> Vec<(Ipv4Net, String)> {
    let mut out = Vec::new();
    for f in friends {
        let name = f.display_name();
        if let Ok(net) = f.address.parse::<Ipv4Net>() {
            out.push((net, name));
            continue;
        }
        if !dns {
            continue;
        }
        match (f.address.trim(), 0u16).to_socket_addrs() {
            Ok(addrs) => {
                let before = out.len();
                for a in addrs {
                    if let SocketAddr::V4(v4) = a {
                        out.push((Ipv4Net::host(*v4.ip()), name.clone()));
                    }
                }
                if out.len() == before {
                    warnings.push(format!(
                        "Friend '{name}' ({}) has no IPv4 address",
                        f.address
                    ));
                }
            }
            Err(e) => warnings.push(format!(
                "Could not look up friend '{name}' ({}): {e}",
                f.address
            )),
        }
    }
    out
}

/// Loose check used by the UI before accepting a friend's address.
pub fn looks_like_hostname(s: &str) -> bool {
    s.contains('.')
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && s.chars().any(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_matches_defaults() {
        let t: Config = toml::from_str(TEMPLATE).unwrap();
        assert_eq!(t, Config::default());
    }

    #[test]
    fn save_round_trips() {
        let dir = std::env::temp_dir().join(format!("lobbyguard-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        let mut c = Config::default();
        save(&path, &c).unwrap();
        assert_eq!(load(&path).unwrap(), c);

        c.friends.push(Friend {
            name: "Bob".into(),
            address: "203.0.113.0/30".into(),
        });
        c.blacklist.push("198.51.100.4".into());
        c.default_mode = Mode::Lock;
        save(&path, &c).unwrap();
        assert_eq!(load(&path).unwrap(), c);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_ranges_parse() {
        let mut w = vec![];
        assert_eq!(
            parse_nets(&Config::default().rockstar.ranges, "t", &mut w).len(),
            DEFAULT_ROCKSTAR_RANGES.len()
        );
        assert!(w.is_empty());
    }

    #[test]
    fn friends_without_dns() {
        let friends = vec![
            Friend {
                name: "Bob".into(),
                address: "203.0.113.0/30".into(),
            },
            Friend {
                name: String::new(),
                address: "198.51.100.4".into(),
            },
            Friend {
                name: "Eve".into(),
                address: "eve.example.net".into(),
            },
        ];
        assert!(has_hostnames(&friends));
        let mut w = vec![];
        let f = resolve_friends(&friends, false, &mut w);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].1, "Bob");
        assert_eq!(f[1].1, "198.51.100.4");
        assert!(w.is_empty());
    }

    #[test]
    fn hostname_check() {
        assert!(looks_like_hostname("alice.ddns.net"));
        assert!(!looks_like_hostname("1.2.3"));
        assert!(!looks_like_hostname("not a host"));
        assert!(!looks_like_hostname("localhost"));
    }

    #[test]
    fn typos_are_rejected() {
        assert!(toml::from_str::<Config>("defualt_mode = \"solo\"").is_err());
    }
}
