//! Discover this device's LAN IPv4 so operators can hand clients a real URL, and
//! work out which base URL a client can actually reach.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

/// Best-effort local IPv4 (Wi‑Fi / Ethernet), skipping loopback.
///
/// Uses the kernel's route selection via a UDP "connect" — same approach as
/// other Gotigin Android apps. Returns `None` offline or on weird networks.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("10.255.255.255:1").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// HTTP base URL of a listener bound to `listen`, for the operator screen.
///
/// A listener on every interface (`0.0.0.0`, the phone) is reached at the LAN
/// address; any other listener only at the address it is bound to — so a
/// desktop gateway bound to 127.0.0.1 says `http://127.0.0.1:<port>`, never a
/// LAN IP that nothing can connect to.
pub fn listen_base_url(listen: SocketAddr) -> String {
    let port = listen.port();
    if !listen.ip().is_unspecified() {
        return format!("http://{listen}");
    }
    if let Some(ip) = local_ipv4() {
        format!("http://{ip}:{port}")
    } else if cfg!(target_os = "android") {
        format!("http://<wifi-ip>:{port}")
    } else {
        format!("http://127.0.0.1:{port}")
    }
}

/// Base URL for the pair answer: the address the client dialled, which it can
/// reach by definition. Its `Host` header (`host[:port]`; no port means the
/// port this connection came in on) wins — it survives port forwards such as
/// `adb forward` — then the local address of the accepted connection, then
/// [`listen_base_url`].
pub fn reachable_base_url(
    host_header: Option<&str>,
    dialled: Option<SocketAddr>,
    listen: SocketAddr,
) -> String {
    let port = dialled.map(|d| d.port()).unwrap_or(listen.port());
    if let Some(base) = host_header.and_then(|h| host_header_base(h, port)) {
        return base;
    }
    if let Some(addr) = dialled.filter(|d| !d.ip().is_unspecified()) {
        return format!("http://{addr}");
    }
    listen_base_url(listen)
}

/// `http://host:port` from a `Host` header value, or `None` when it is not a
/// plain host name / IP literal with an optional port.
fn host_header_base(raw: &str, default_port: u16) -> Option<String> {
    let h = raw.trim();
    if h.is_empty()
        || h.len() > 255
        || !h
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
    {
        return None;
    }
    let (host, port) = if let Some(rest) = h.strip_prefix('[') {
        let (ip, after) = rest.split_once(']')?;
        ip.parse::<Ipv6Addr>().ok()?;
        let port = match after {
            "" => default_port,
            p => p.strip_prefix(':')?.parse().ok()?,
        };
        (format!("[{ip}]"), port)
    } else {
        let (host, port) = match h.split_once(':') {
            Some((host, p)) => (host, p.parse().ok()?),
            None => (h, default_port),
        };
        if host.is_empty() || host.contains(['[', ']']) {
            return None;
        }
        (host.to_string(), port)
    };
    if port == 0 {
        return None;
    }
    Some(format!("http://{host}:{port}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn a_loopback_listener_is_announced_on_loopback() {
        // Never the LAN IP: nothing outside this machine can reach 127.0.0.1.
        assert_eq!(listen_base_url(addr("127.0.0.1:18765")), "http://127.0.0.1:18765");
        assert_eq!(listen_base_url(addr("[::1]:18765")), "http://[::1]:18765");
        assert_eq!(listen_base_url(addr("192.168.1.40:18765")), "http://192.168.1.40:18765");
    }

    #[test]
    fn an_any_address_listener_is_announced_on_the_lan() {
        let base = listen_base_url(addr("0.0.0.0:18765"));
        assert!(!base.contains("0.0.0.0"), "{base}");
        assert!(base.ends_with(":18765"), "{base}");
    }

    #[test]
    fn the_pair_answer_is_the_address_the_client_dialled() {
        let listen = addr("127.0.0.1:18765");
        let dialled = Some(addr("127.0.0.1:18765"));
        // Host header with a port: exactly what the client dialled (port forwards too).
        assert_eq!(
            reachable_base_url(Some("127.0.0.1:28765"), dialled, listen),
            "http://127.0.0.1:28765"
        );
        assert_eq!(
            reachable_base_url(Some("192.168.1.40:18765"), Some(addr("192.168.1.40:18765")), addr("0.0.0.0:18765")),
            "http://192.168.1.40:18765"
        );
        // No port in Host: the port this connection came in on.
        assert_eq!(reachable_base_url(Some("localhost"), dialled, listen), "http://localhost:18765");
        assert_eq!(reachable_base_url(Some("[::1]"), Some(addr("[::1]:5000")), listen), "http://[::1]:5000");
        assert_eq!(reachable_base_url(Some("[::1]:5001"), None, listen), "http://[::1]:5001");
        // No Host header: the connection's local address.
        assert_eq!(reachable_base_url(None, Some(addr("127.0.0.1:5555")), listen), "http://127.0.0.1:5555");
        // Nothing usable: the listener's own address (loopback stays loopback).
        assert_eq!(reachable_base_url(None, None, listen), "http://127.0.0.1:18765");
    }

    #[test]
    fn odd_host_headers_fall_back_to_the_connection() {
        let listen = addr("127.0.0.1:18765");
        let dialled = Some(addr("127.0.0.1:18765"));
        for bad in [
            "",
            "evil.example/path",
            "a b",
            "host:notaport",
            "host:0",
            "[::1",
            "[not-ip]:80",
            "user@host",
            "\"quoted\"",
        ] {
            assert_eq!(
                reachable_base_url(Some(bad), dialled, listen),
                "http://127.0.0.1:18765",
                "{bad:?}"
            );
        }
    }
}
