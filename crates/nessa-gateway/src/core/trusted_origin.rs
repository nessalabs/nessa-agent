//! Loopback and desktop-shell origins this process trusts, shared by every
//! context that checks a browser `Origin`: request admission in the server and
//! agents entrypoints, and current browser-session admission.

/// Accept the desktop shell origin or a loopback `http(s)` origin with an
/// optional numeric port. Anything else, including userinfo tricks and paths,
/// is rejected.
pub fn is_trusted_origin_value(origin: &str) -> bool {
    if origin == "tauri://localhost" {
        return true;
    }
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .and_then(loopback_authority)
        .is_some()
}

/// The port a loopback authority (`127.0.0.1`, `localhost` or `[::1]`, with
/// an optional numeric port) names, `Some(None)` when it names none, and
/// `None` for any other authority.
pub fn loopback_authority(authority: &str) -> Option<Option<u16>> {
    authority_on(&["127.0.0.1", "localhost", "[::1]"], authority)
}

/// A numeric loopback authority, `127.0.0.1` or `[::1]` with an optional
/// port: the hosts the SDK lets a browser's cookie session use plain WS on
/// (`isLoopbackWebSocketUrl` in `@nessa/client`). A name such as
/// `localhost` is left out, as it is there.
pub fn numeric_loopback_authority(authority: &str) -> Option<Option<u16>> {
    authority_on(&["127.0.0.1", "[::1]"], authority)
}

fn authority_on(hosts: &[&str], authority: &str) -> Option<Option<u16>> {
    hosts.iter().find_map(|host| {
        if authority == *host {
            return Some(None);
        }
        let port = authority.strip_prefix(host)?.strip_prefix(':')?;
        if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        port.parse::<u16>().ok().map(Some)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_untrusted_browser_origin() {
        for origin in [
            "https://evil.example",
            "http://localhost:80@evil.example",
            "http://127.0.0.1:5173/evil",
            "http://localhost:",
            "http://localhost:65536",
            "http://localhost:+80",
            "null",
        ] {
            assert!(!is_trusted_origin_value(origin), "accepted {origin}");
        }
    }

    #[test]
    fn names_the_port_of_a_loopback_authority_only() {
        assert_eq!(loopback_authority("127.0.0.1:51235"), Some(Some(51235)));
        assert_eq!(loopback_authority("[::1]"), Some(None));
        assert_eq!(loopback_authority("localhost:80"), Some(Some(80)));
        for authority in [
            "127.0.0.1:",
            "127.0.0.1:65536",
            "127.0.0.1.evil.example",
            "evil:1",
            "127.0.0.1:1@evil",
            "",
        ] {
            assert_eq!(loopback_authority(authority), None, "{authority}");
        }
    }

    #[test]
    fn accepts_loopback_browser_origin() {
        assert!(is_trusted_origin_value("http://127.0.0.1:5173"));
        assert!(is_trusted_origin_value("https://localhost"));
        assert!(is_trusted_origin_value("http://[::1]:5173"));
        assert!(is_trusted_origin_value("tauri://localhost"));
    }
}
