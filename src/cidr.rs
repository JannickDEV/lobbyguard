//! Minimal IPv4 CIDR type (no extra crate needed).

use std::{fmt, net::Ipv4Addr, str::FromStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ipv4Net {
    base: u32,
    prefix: u8,
}

impl Ipv4Net {
    pub fn new(addr: Ipv4Addr, prefix: u8) -> Option<Self> {
        (prefix <= 32).then(|| Self {
            base: u32::from(addr) & mask(prefix),
            prefix,
        })
    }

    pub fn host(addr: Ipv4Addr) -> Self {
        Self {
            base: u32::from(addr),
            prefix: 32,
        }
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        u32::from(ip) & mask(self.prefix) == self.base
    }
}

fn mask(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    }
}

impl FromStr for Ipv4Net {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let (ip, prefix) = match s.split_once('/') {
            Some((ip, p)) => (
                ip,
                p.parse::<u8>()
                    .map_err(|_| format!("bad prefix in '{s}'"))?,
            ),
            None => (s, 32),
        };
        let ip: Ipv4Addr = ip
            .parse()
            .map_err(|_| format!("'{s}' is not an IPv4 address/CIDR"))?;
        Ipv4Net::new(ip, prefix).ok_or_else(|| format!("prefix too large in '{s}'"))
    }
}

impl fmt::Display for Ipv4Net {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.prefix == 32 {
            write!(f, "{}", Ipv4Addr::from(self.base))
        } else {
            write!(f, "{}/{}", Ipv4Addr::from(self.base), self.prefix)
        }
    }
}

/// Union of two range lists, sorted and de-duplicated.
pub fn merge(a: &[Ipv4Net], b: &[Ipv4Net]) -> Vec<Ipv4Net> {
    let mut v: Vec<Ipv4Net> = a.iter().chain(b).copied().collect();
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_matches() {
        let n: Ipv4Net = "192.81.240.0/21".parse().unwrap();
        assert!(n.contains("192.81.240.1".parse().unwrap()));
        assert!(n.contains("192.81.247.255".parse().unwrap()));
        assert!(!n.contains("192.81.248.0".parse().unwrap()));
        assert_eq!(n.to_string(), "192.81.240.0/21");
    }

    #[test]
    fn host_and_normalisation() {
        let h: Ipv4Net = "203.0.113.7".parse().unwrap();
        assert!(h.contains("203.0.113.7".parse().unwrap()));
        assert!(!h.contains("203.0.113.8".parse().unwrap()));
        let n: Ipv4Net = "10.1.2.3/8".parse().unwrap();
        assert_eq!(n.to_string(), "10.0.0.0/8");
        let all: Ipv4Net = "0.0.0.0/0".parse().unwrap();
        assert!(all.contains("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn rejects_garbage() {
        assert!("1.2.3.4/33".parse::<Ipv4Net>().is_err());
        assert!("example.com".parse::<Ipv4Net>().is_err());
        assert!("1.2.3/24".parse::<Ipv4Net>().is_err());
    }
}
