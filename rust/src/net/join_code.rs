//! Crockford Base32 join-code encoding, target parsing, local LAN IPv4 detection,
//! and player-name sanitization.
//!
//! Pure Rust (Godot-free) and unit-tested directly under `cargo test`.
//!
//! # Join Code Format
//! Encodes `IPv4 (4 bytes) + port BE (2 bytes) + CRC-8 (1 byte) = 7 bytes (56 bits)`
//! into 12 Crockford Base32 characters (60 bits with 4 zero padding bits) formatted as:
//! `FRIZ-XXXX-XXXX-XXXX`.

use crate::net::{DEFAULT_MP_PORT, MAX_PLAYER_NAME_LEN};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs, UdpSocket};

const JOIN_CODE_PREFIX: &str = "FRIZ";
const JOIN_CODE_DATA_CHARS: usize = 12;
const JOIN_CODE_PAYLOAD_BYTES: usize = 7;
const JOIN_CODE_PAD_BITS: u32 = 4;
const CRC8_POLY: u8 = 0x07;
const DEFAULT_PLAYER_NAME: &str = "Ferret";

const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn crc8(bytes: &[u8]) -> u8 {
    let mut crc = 0_u8;
    for &b in bytes {
        crc ^= b;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ CRC8_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn decode_crockford_char(ch: char) -> Result<u8, String> {
    let upper = ch.to_ascii_uppercase();
    let val = match upper {
        '0' | 'O' => 0,
        '1' | 'I' | 'L' => 1,
        '2' => 2,
        '3' => 3,
        '4' => 4,
        '5' => 5,
        '6' => 6,
        '7' => 7,
        '8' => 8,
        '9' => 9,
        'A' => 10,
        'B' => 11,
        'C' => 12,
        'D' => 13,
        'E' => 14,
        'F' => 15,
        'G' => 16,
        'H' => 17,
        'J' => 18,
        'K' => 19,
        'M' => 20,
        'N' => 21,
        'P' => 22,
        'Q' => 23,
        'R' => 24,
        'S' => 25,
        'T' => 26,
        'V' => 27,
        'W' => 28,
        'X' => 29,
        'Y' => 30,
        'Z' => 31,
        _ => return Err(format!("invalid character '{ch}' in join code")),
    };
    Ok(val)
}

/// Encodes an IPv4 address and UDP port into a checksummed Crockford Base32 join code
/// formatted as `FRIZ-XXXX-XXXX-XXXX`.
pub fn encode_join_code(ip: Ipv4Addr, port: u16) -> String {
    let octets = ip.octets();
    let port_be = port.to_be_bytes();
    let mut payload = [0_u8; JOIN_CODE_PAYLOAD_BYTES];
    payload[0..4].copy_from_slice(&octets);
    payload[4..6].copy_from_slice(&port_be);
    payload[6] = crc8(&payload[0..6]);

    let mut bits = 0_u64;
    for &byte in &payload {
        bits = (bits << 8) | u64::from(byte);
    }
    // Shift left to place 4 zero padding bits in the LSBs of the 12th Base32 symbol.
    bits <<= JOIN_CODE_PAD_BITS;

    let mut chars = [b'0'; JOIN_CODE_DATA_CHARS];
    for idx in 0..JOIN_CODE_DATA_CHARS {
        let shift = (JOIN_CODE_DATA_CHARS - 1 - idx) * 5;
        let sym = ((bits >> shift) & 0x1F) as usize;
        chars[idx] = CROCKFORD_ALPHABET[sym];
    }

    let g0 = std::str::from_utf8(&chars[0..4]).unwrap_or("0000");
    let g1 = std::str::from_utf8(&chars[4..8]).unwrap_or("0000");
    let g2 = std::str::from_utf8(&chars[8..12]).unwrap_or("0000");
    format!("{JOIN_CODE_PREFIX}-{g0}-{g1}-{g2}")
}

/// Decodes and CRC-8 verifies a `FRIZ-XXXX-XXXX-XXXX` join code (case-insensitive,
/// ignoring hyphens and whitespace).
pub fn decode_join_code(raw: &str) -> Result<(Ipv4Addr, u16), String> {
    let mut cleaned = String::with_capacity(JOIN_CODE_DATA_CHARS + JOIN_CODE_PREFIX.len());
    for ch in raw.chars() {
        if ch.is_ascii_whitespace() || ch == '-' || ch == '_' {
            continue;
        }
        cleaned.push(ch.to_ascii_uppercase());
    }

    let body = cleaned
        .strip_prefix(JOIN_CODE_PREFIX)
        .unwrap_or(&cleaned);

    if body.len() != JOIN_CODE_DATA_CHARS {
        return Err(format!(
            "join code must have {JOIN_CODE_DATA_CHARS} data characters (got {})",
            body.len()
        ));
    }

    let mut bits = 0_u64;
    for ch in body.chars() {
        let sym = u64::from(decode_crockford_char(ch)?);
        bits = (bits << 5) | sym;
    }

    let pad_mask = (1_u64 << JOIN_CODE_PAD_BITS) - 1;
    if (bits & pad_mask) != 0 {
        return Err("join code padding bits are corrupted".to_string());
    }
    bits >>= JOIN_CODE_PAD_BITS;

    let mut payload = [0_u8; JOIN_CODE_PAYLOAD_BYTES];
    for idx in (0..JOIN_CODE_PAYLOAD_BYTES).rev() {
        payload[idx] = (bits & 0xFF) as u8;
        bits >>= 8;
    }

    let expected_crc = crc8(&payload[0..6]);
    if payload[6] != expected_crc {
        return Err("join code checksum mismatch (check for typos)".to_string());
    }

    let ip = Ipv4Addr::new(payload[0], payload[1], payload[2], payload[3]);
    let port = u16::from_be_bytes([payload[4], payload[5]]);
    if port == 0 {
        return Err("join code encodes invalid port 0".to_string());
    }
    Ok((ip, port))
}

fn looks_like_join_code(trimmed: &str) -> bool {
    let mut upper_prefix = String::with_capacity(JOIN_CODE_PREFIX.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_whitespace() || ch == '-' || ch == '_' {
            continue;
        }
        upper_prefix.push(ch.to_ascii_uppercase());
        if upper_prefix.len() == JOIN_CODE_PREFIX.len() {
            break;
        }
    }
    upper_prefix == JOIN_CODE_PREFIX
        && (trimmed.contains('-') || trimmed.len() >= JOIN_CODE_PREFIX.len() + JOIN_CODE_DATA_CHARS)
}

/// Parses a user-supplied join target: accepts `FRIZ-...` join codes, `IP:port`,
/// `[IPv6]:port`, `localhost:port`, `host:port`, or bare IPv4/IPv6/hostname
/// (defaulting to [`DEFAULT_MP_PORT`]).
pub fn parse_join_target(raw: &str) -> Result<SocketAddr, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("join target is empty".to_string());
    }

    if looks_like_join_code(trimmed) {
        let (ip, port) = decode_join_code(trimmed)?;
        return Ok(SocketAddr::V4(SocketAddrV4::new(ip, port)));
    }

    if let Ok(ip) = trimmed.parse::<Ipv4Addr>() {
        return Ok(SocketAddr::V4(SocketAddrV4::new(ip, DEFAULT_MP_PORT)));
    }
    if let Ok(ip) = trimmed.parse::<Ipv6Addr>() {
        return Ok(SocketAddr::V6(SocketAddrV6::new(ip, DEFAULT_MP_PORT, 0, 0)));
    }
    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        return Ok(addr);
    }

    let host_with_port = if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:{DEFAULT_MP_PORT}")
    };

    let resolved: Vec<SocketAddr> = host_with_port
        .to_socket_addrs()
        .map_err(|err| format!("failed to resolve '{trimmed}': {err}"))?
        .collect();

    if let Some(v4) = resolved.iter().copied().find(SocketAddr::is_ipv4) {
        return Ok(v4);
    }
    if let Some(v6) = resolved.iter().copied().find(SocketAddr::is_ipv6) {
        return Ok(v6);
    }
    Err(format!("no addresses found for '{trimmed}'"))
}

/// Detects the primary outbound LAN IPv4 address using a non-blocking UDP route lookup.
///
/// Sends zero packets on the wire. Probes the public route first, then private RFC1918
/// subnets (so offline LAN parties still discover a real interface), and finally falls
/// back to `127.0.0.1`.
pub fn detect_local_lan_ipv4() -> Ipv4Addr {
    const ROUTE_PROBES: [&str; 4] = [
        "8.8.8.8:80",
        "192.168.1.1:80",
        "10.0.0.1:80",
        "172.16.0.1:80",
    ];
    for probe in ROUTE_PROBES {
        let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
            return Ipv4Addr::LOCALHOST;
        };
        if socket.connect(probe).is_err() {
            continue;
        }
        if let Ok(SocketAddr::V4(addr)) = socket.local_addr()
            && !addr.ip().is_unspecified()
            && !addr.ip().is_loopback()
        {
            return *addr.ip();
        }
    }
    Ipv4Addr::LOCALHOST
}

/// Computes the `/24` directed subnet broadcast address for private RFC1918 IPv4 addresses.
pub const fn directed_subnet_broadcast(ip: Ipv4Addr) -> Option<Ipv4Addr> {
    if !ip.is_private() {
        return None;
    }
    let octets = ip.octets();
    Some(Ipv4Addr::new(octets[0], octets[1], octets[2], 255))
}

/// Strips control characters, trims whitespace, and caps length to `max_chars` (preserving empty).
pub fn sanitize_short_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect();
    cleaned.trim().to_string()
}

/// Strips control chars, trims whitespace, caps length to `max_chars`, and substitutes
/// `fallback` if empty.
pub fn sanitize_short_tag(raw: &str, fallback: &str, max_chars: usize) -> String {
    let trimmed = sanitize_short_text(raw, max_chars);
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// Trims whitespace, strips control characters, caps length at [`MAX_PLAYER_NAME_LEN`] chars,
/// and falls back to `"Ferret"` when the resulting name is empty.
pub fn sanitize_player_name(raw: &str) -> String {
    sanitize_short_tag(raw, DEFAULT_PLAYER_NAME, MAX_PLAYER_NAME_LEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_code_round_trips_ipv4_and_port() {
        let cases = [
            (Ipv4Addr::new(192, 168, 1, 42), 7777),
            (Ipv4Addr::new(127, 0, 0, 1), 49152),
            (Ipv4Addr::new(10, 0, 0, 255), 65535),
            (Ipv4Addr::new(172, 16, 254, 1), 1),
        ];
        for (ip, port) in cases {
            let code = encode_join_code(ip, port);
            assert_eq!(code.len(), 19, "expected FRIZ-XXXX-XXXX-XXXX, got {code}");
            assert!(code.starts_with("FRIZ-"), "missing prefix: {code}");
            let (dec_ip, dec_port) = decode_join_code(&code).expect("decode join code");
            assert_eq!((dec_ip, dec_port), (ip, port));
        }
    }

    #[test]
    fn join_code_accepts_lowercase_spaces_and_crockford_aliases() {
        let ip = Ipv4Addr::new(192, 168, 12, 34);
        let port = 7777;
        let code = encode_join_code(ip, port);
        let messy = format!("  {}  ", code.to_lowercase().replace('-', " "));
        let (dec_ip, dec_port) = decode_join_code(&messy).expect("decode messy code");
        assert_eq!((dec_ip, dec_port), (ip, port));

        let stripped = code.replace('-', "");
        assert_eq!(decode_join_code(&stripped).expect("stripped"), (ip, port));
    }

    #[test]
    fn join_code_rejects_typo_and_wrong_length() {
        let code = encode_join_code(Ipv4Addr::new(192, 168, 1, 10), 7777);
        let mut chars: Vec<char> = code.chars().collect();
        let last = chars.len() - 1;
        chars[last] = if chars[last] == '0' { '8' } else { '0' };
        let mutated: String = chars.into_iter().collect();
        assert!(decode_join_code(&mutated).is_err(), "expected checksum failure for {mutated}");
        assert!(decode_join_code("FRIZ-1234-5678").is_err());
        assert!(decode_join_code("FRIZ-1234-5678-90AB-CDEF").is_err());
        assert!(decode_join_code(&encode_join_code(Ipv4Addr::LOCALHOST, 0)).is_err());
    }

    #[test]
    fn parse_join_target_handles_codes_ips_and_hostnames() {
        let ip = Ipv4Addr::new(127, 0, 0, 1);
        let code = encode_join_code(ip, 8888);
        assert_eq!(
            parse_join_target(&code).expect("code target"),
            SocketAddr::V4(SocketAddrV4::new(ip, 8888))
        );
        assert_eq!(
            parse_join_target("127.0.0.1:9001").expect("ip:port"),
            SocketAddr::V4(SocketAddrV4::new(ip, 9001))
        );
        assert_eq!(
            parse_join_target("10.1.2.3").expect("bare ip"),
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(10, 1, 2, 3), DEFAULT_MP_PORT))
        );
        let lh = parse_join_target("localhost:7779").expect("localhost:port");
        assert_eq!(lh.port(), 7779);
        assert!(parse_join_target("   ").is_err());

        assert_eq!(
            parse_join_target("[::1]:7777").expect("ipv6 loopback with port"),
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 7777, 0, 0))
        );
        assert_eq!(
            parse_join_target("::1").expect("bare ipv6 loopback"),
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, DEFAULT_MP_PORT, 0, 0))
        );
        let doc_v6: Ipv6Addr = "2001:db8::1".parse().expect("valid ipv6 literal");
        assert_eq!(
            parse_join_target("[2001:db8::1]:8888").expect("ipv6 doc with port"),
            SocketAddr::V6(SocketAddrV6::new(doc_v6, 8888, 0, 0))
        );
        assert_eq!(
            parse_join_target("2001:db8::1").expect("bare ipv6 doc"),
            SocketAddr::V6(SocketAddrV6::new(doc_v6, DEFAULT_MP_PORT, 0, 0))
        );
    }

    #[test]
    fn sanitize_player_name_filters_controls_and_caps_len() {
        assert_eq!(sanitize_player_name("  "), "Ferret");
        assert_eq!(sanitize_player_name("\n\t\r"), "Ferret");
        assert_eq!(sanitize_player_name("  Frizzy\nFoe!  "), "FrizzyFoe!");
        let long = "a".repeat(50);
        assert_eq!(sanitize_player_name(&long).chars().count(), MAX_PLAYER_NAME_LEN);
    }

    #[test]
    fn detect_local_lan_ipv4_returns_valid_non_unspecified_addr() {
        let ip = detect_local_lan_ipv4();
        assert!(!ip.is_unspecified());
    }

    #[test]
    fn directed_subnet_broadcast_handles_rfc1918_and_public_ips() {
        assert_eq!(
            directed_subnet_broadcast(Ipv4Addr::new(192, 168, 42, 7)),
            Some(Ipv4Addr::new(192, 168, 42, 255))
        );
        assert_eq!(
            directed_subnet_broadcast(Ipv4Addr::new(10, 1, 2, 3)),
            Some(Ipv4Addr::new(10, 1, 2, 255))
        );
        assert_eq!(directed_subnet_broadcast(Ipv4Addr::LOCALHOST), None);
        assert_eq!(directed_subnet_broadcast(Ipv4Addr::new(8, 8, 8, 8)), None);
    }
}
