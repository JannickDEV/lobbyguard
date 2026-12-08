//! Just enough IPv4/UDP parsing to make a filtering decision.
//! Packets are never modified, so no checksum work is needed.

use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpV4 {
    pub src: Ipv4Addr,
    pub dst: Ipv4Addr,
    pub src_port: u16,
    pub dst_port: u16,
    pub payload_len: usize,
}

pub fn parse_udp_v4(buf: &[u8]) -> Option<UdpV4> {
    if buf.len() < 20 || buf[0] >> 4 != 4 {
        return None;
    }
    let ihl = usize::from(buf[0] & 0x0f) * 4;
    if ihl < 20 || buf.len() < ihl + 8 || buf[9] != 17 {
        return None;
    }
    // Non-first fragments carry no UDP header.
    if u16::from_be_bytes([buf[6], buf[7]]) & 0x1fff != 0 {
        return None;
    }
    let udp = &buf[ihl..];
    let udp_len = usize::from(u16::from_be_bytes([udp[4], udp[5]]));
    Some(UdpV4 {
        src: Ipv4Addr::new(buf[12], buf[13], buf[14], buf[15]),
        dst: Ipv4Addr::new(buf[16], buf[17], buf[18], buf[19]),
        src_port: u16::from_be_bytes([udp[0], udp[1]]),
        dst_port: u16::from_be_bytes([udp[2], udp[3]]),
        payload_len: udp_len.saturating_sub(8).min(udp.len() - 8),
    })
}

#[cfg(test)]
pub fn build_udp_v4(
    src: Ipv4Addr,
    dst: Ipv4Addr,
    sport: u16,
    dport: u16,
    payload: usize,
) -> Vec<u8> {
    let total = 20 + 8 + payload;
    let mut p = vec![0u8; total];
    p[0] = 0x45;
    p[2..4].copy_from_slice(&(total as u16).to_be_bytes());
    p[8] = 64;
    p[9] = 17;
    p[12..16].copy_from_slice(&src.octets());
    p[16..20].copy_from_slice(&dst.octets());
    p[20..22].copy_from_slice(&sport.to_be_bytes());
    p[22..24].copy_from_slice(&dport.to_be_bytes());
    p[24..26].copy_from_slice(&((8 + payload) as u16).to_be_bytes());
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_udp() {
        let pkt = build_udp_v4([1, 2, 3, 4].into(), [5, 6, 7, 8].into(), 6672, 6672, 63);
        let u = parse_udp_v4(&pkt).unwrap();
        assert_eq!(u.src, Ipv4Addr::new(1, 2, 3, 4));
        assert_eq!(u.dst, Ipv4Addr::new(5, 6, 7, 8));
        assert_eq!((u.src_port, u.dst_port, u.payload_len), (6672, 6672, 63));
    }

    #[test]
    fn rejects_non_udp_and_truncated() {
        let mut pkt = build_udp_v4([1, 2, 3, 4].into(), [5, 6, 7, 8].into(), 1, 2, 10);
        assert!(parse_udp_v4(&pkt[..25]).is_none());
        pkt[9] = 6; // TCP
        assert!(parse_udp_v4(&pkt).is_none());
    }

    #[test]
    fn rejects_later_fragments() {
        let mut pkt = build_udp_v4([1, 2, 3, 4].into(), [5, 6, 7, 8].into(), 1, 2, 10);
        pkt[7] = 0x10;
        assert!(parse_udp_v4(&pkt).is_none());
    }

    #[test]
    fn clamps_lying_length_field() {
        let mut pkt = build_udp_v4([1, 2, 3, 4].into(), [5, 6, 7, 8].into(), 1, 2, 10);
        pkt[24..26].copy_from_slice(&5000u16.to_be_bytes());
        assert_eq!(parse_udp_v4(&pkt).unwrap().payload_len, 10);
    }
}
