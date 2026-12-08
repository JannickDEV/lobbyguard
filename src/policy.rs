//! The allow/drop decision. Pure logic, no I/O, so it is unit-tested.

use std::{collections::HashSet, fmt, net::Ipv4Addr};

use crate::cidr::Ipv4Net;

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Pass everything; just show who you're connected to.
    Open,
    /// Nobody but Rockstar services (and your LAN, if enabled).
    #[default]
    Solo,
    /// Solo plus the friends in config.toml.
    Whitelist,
    /// Freeze the current lobby: people already in it stay, newcomers are blocked.
    Lock,
    /// Everyone except the IPs on the blacklist.
    Blacklist,
}

impl Mode {
    pub fn describe(self) -> &'static str {
        match self {
            Mode::Open => "passing all traffic (monitor only)",
            Mode::Solo => "blocking every player",
            Mode::Whitelist => "allowing only friends from config.toml",
            Mode::Lock => "lobby locked: current players + friends only",
            Mode::Blacklist => "blocking only blacklisted IPs",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Mode::Open => "open",
            Mode::Solo => "solo",
            Mode::Whitelist => "whitelist",
            Mode::Lock => "lock",
            Mode::Blacklist => "blacklist",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Open,
    Rockstar,
    Lan,
    Friend,
    Member,
    NotBlacklisted,
    AllowedSize,
    ManualAllow,
    ManualBlock,
    Blacklisted,
    Stranger,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Reason::Open => "open mode",
            Reason::Rockstar => "Rockstar service",
            Reason::Lan => "LAN",
            Reason::Friend => "friend",
            Reason::Member => "lobby member",
            Reason::NotBlacklisted => "not blacklisted",
            Reason::AllowedSize => "allowed packet size",
            Reason::ManualAllow => "manually allowed",
            Reason::ManualBlock => "manually blocked",
            Reason::Blacklisted => "blacklisted",
            Reason::Stranger => "stranger",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub allow: bool,
    pub reason: Reason,
}

#[derive(Debug, Default)]
pub struct Policy {
    pub mode: Mode,
    pub rockstar: Vec<Ipv4Net>,
    pub friends: Vec<(Ipv4Net, String)>,
    pub blacklist: Vec<Ipv4Net>,
    /// Snapshot taken when the lobby was locked.
    pub members: HashSet<Ipv4Addr>,
    pub manual_allow: HashSet<Ipv4Addr>,
    pub manual_block: HashSet<Ipv4Addr>,
    pub allow_lan: bool,
    /// The user's local network ranges (from Settings).
    pub lan: Vec<Ipv4Net>,
    /// Payload sizes let through from strangers in restrictive modes (empty by default).
    pub stranger_sizes: HashSet<usize>,
}

impl Policy {
    pub fn decide(&self, remote: Ipv4Addr, payload_len: usize) -> Verdict {
        let allow = |reason: Reason| Verdict {
            allow: true,
            reason,
        };
        let deny = |reason: Reason| Verdict {
            allow: false,
            reason,
        };

        if self.mode == Mode::Open {
            return allow(Reason::Open);
        }
        if self.manual_block.contains(&remote) {
            return deny(Reason::ManualBlock);
        }
        if self.manual_allow.contains(&remote) {
            return allow(Reason::ManualAllow);
        }
        if self.is_rockstar(remote) {
            return allow(Reason::Rockstar);
        }
        if self.allow_lan && self.is_lan(remote) {
            return allow(Reason::Lan);
        }
        if self.blacklist.iter().any(|n| n.contains(remote)) {
            return deny(Reason::Blacklisted);
        }
        let friend = self.friend_name(remote).is_some();
        match self.mode {
            Mode::Open => allow(Reason::Open),
            Mode::Blacklist => allow(Reason::NotBlacklisted),
            Mode::Whitelist | Mode::Lock if friend => allow(Reason::Friend),
            Mode::Lock if self.members.contains(&remote) => allow(Reason::Member),
            Mode::Solo | Mode::Whitelist | Mode::Lock => {
                if self.stranger_sizes.contains(&payload_len) {
                    allow(Reason::AllowedSize)
                } else {
                    deny(Reason::Stranger)
                }
            }
        }
    }

    pub fn is_rockstar(&self, ip: Ipv4Addr) -> bool {
        self.rockstar.iter().any(|n| n.contains(ip))
    }

    pub fn friend_name(&self, ip: Ipv4Addr) -> Option<&str> {
        self.friends
            .iter()
            .find(|(n, _)| n.contains(ip))
            .map(|(_, name)| name.as_str())
    }

    pub fn is_lan(&self, ip: Ipv4Addr) -> bool {
        self.lan.iter().any(|n| n.contains(ip))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    fn policy(mode: Mode) -> Policy {
        Policy {
            mode,
            rockstar: vec!["192.81.240.0/21".parse().unwrap()],
            friends: vec![("203.0.113.7".parse().unwrap(), "Alice".into())],
            blacklist: vec!["198.51.100.0/24".parse().unwrap()],
            allow_lan: true,
            lan: vec!["192.168.0.0/16".parse().unwrap()],
            ..Default::default()
        }
    }

    #[test]
    fn open_allows_everything() {
        let p = policy(Mode::Open);
        assert!(p.decide(ip("198.51.100.1"), 100).allow);
    }

    #[test]
    fn solo_blocks_players_but_not_rockstar_or_lan() {
        let p = policy(Mode::Solo);
        assert_eq!(p.decide(ip("8.8.8.8"), 100).reason, Reason::Stranger);
        assert!(
            !p.decide(ip("203.0.113.7"), 100).allow,
            "friends are blocked in solo"
        );
        assert_eq!(p.decide(ip("192.81.241.5"), 100).reason, Reason::Rockstar);
        assert_eq!(p.decide(ip("192.168.1.20"), 100).reason, Reason::Lan);
    }

    #[test]
    fn whitelist_allows_friends() {
        let p = policy(Mode::Whitelist);
        let v = p.decide(ip("203.0.113.7"), 100);
        assert!(v.allow);
        assert_eq!(p.friend_name(ip("203.0.113.7")), Some("Alice"));
        assert!(!p.decide(ip("8.8.8.8"), 100).allow);
    }

    #[test]
    fn lock_allows_members_and_friends_only() {
        let mut p = policy(Mode::Lock);
        p.members.insert(ip("1.1.1.1"));
        assert_eq!(p.decide(ip("1.1.1.1"), 100).reason, Reason::Member);
        assert_eq!(p.decide(ip("203.0.113.7"), 100).reason, Reason::Friend);
        assert!(!p.decide(ip("1.1.1.2"), 100).allow);
    }

    #[test]
    fn blacklist_mode() {
        let p = policy(Mode::Blacklist);
        assert!(p.decide(ip("8.8.8.8"), 100).allow);
        assert_eq!(
            p.decide(ip("198.51.100.9"), 100).reason,
            Reason::Blacklisted
        );
    }

    #[test]
    fn manual_overrides_win() {
        let mut p = policy(Mode::Solo);
        p.manual_allow.insert(ip("8.8.8.8"));
        p.manual_block.insert(ip("192.81.241.5"));
        assert!(p.decide(ip("8.8.8.8"), 1).allow);
        assert!(!p.decide(ip("192.81.241.5"), 1).allow);
    }

    #[test]
    fn stranger_sizes() {
        let mut p = policy(Mode::Solo);
        p.stranger_sizes.insert(12);
        assert_eq!(p.decide(ip("8.8.8.8"), 12).reason, Reason::AllowedSize);
        assert!(!p.decide(ip("8.8.8.8"), 13).allow);
    }

    #[test]
    fn lan_can_be_disabled() {
        let mut p = policy(Mode::Solo);
        p.allow_lan = false;
        assert!(!p.decide(ip("192.168.1.20"), 1).allow);
    }

    #[test]
    fn only_configured_lan_ranges_count() {
        // Configured for 192.168.x.x only: 10.x and 172.16.x are strangers.
        let p = policy(Mode::Solo);
        assert_eq!(p.decide(ip("192.168.178.30"), 1).reason, Reason::Lan);
        assert_eq!(p.decide(ip("10.0.0.5"), 1).reason, Reason::Stranger);
        assert_eq!(p.decide(ip("172.16.4.2"), 1).reason, Reason::Stranger);
    }
}
