use std::{
    fmt::Write,
    net::{Ipv4Addr, Ipv6Addr},
};

/// Scheme admitted by [`HttpOrigin`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HttpScheme {
    /// Plain HTTP (`http://`, default port 80).
    Http,
    /// HTTP over TLS (`https://`, default port 443).
    Https,
}

impl HttpScheme {
    /// Canonical lower-case scheme name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }

    /// Standard TCP port for this scheme.
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// Canonical `http://` or `https://` origin with no userinfo, path, query, or fragment.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HttpOrigin {
    scheme: HttpScheme,
    origin: String,
    host: String,
    loopback: bool,
    ipv6: bool,
}

impl HttpOrigin {
    /// Parse and canonicalize an `http://` or `https://` origin.
    ///
    /// Rejects empty strings, userinfo (`@`), backslashes, whitespace, control
    /// bytes, query strings, fragments, non-root paths, empty or zero ports,
    /// trailing dots, and ambiguous numeric IPv4 shorthands.
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty()
            || raw.bytes().any(|byte| {
                byte == b'@'
                    || byte == b'\\'
                    || byte == b'?'
                    || byte == b'#'
                    || byte.is_ascii_control()
                    || byte.is_ascii_whitespace()
            })
        {
            return None;
        }
        let (scheme_raw, rest) = raw.split_once("://")?;
        let scheme = if scheme_raw.eq_ignore_ascii_case("http") {
            HttpScheme::Http
        } else if scheme_raw.eq_ignore_ascii_case("https") {
            HttpScheme::Https
        } else {
            return None;
        };
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        if authority.is_empty() || authority.contains('/') || authority.ends_with(':') {
            return None;
        }
        let (canonical_host, explicit_port, loopback, ipv6) = parse_authority(authority)?;
        let port = explicit_port.filter(|&port| port != scheme.default_port());
        let host = match port {
            Some(port) => format!("{canonical_host}:{port}"),
            None => canonical_host,
        };
        let origin = format!("{}://{host}", scheme.as_str());
        Some(Self {
            scheme,
            origin,
            host,
            loopback,
            ipv6,
        })
    }

    /// Scheme of this origin.
    pub const fn scheme(&self) -> HttpScheme {
        self.scheme
    }

    /// Whether the origin uses `https`.
    pub const fn is_https(&self) -> bool {
        matches!(self.scheme, HttpScheme::Https)
    }

    /// Whether the origin names `127.0.0.1`, `localhost`, or `[::1]`.
    pub const fn is_loopback(&self) -> bool {
        self.loopback
    }

    /// Whether the host is an IPv6 literal (`[...]`).
    pub const fn is_ipv6(&self) -> bool {
        self.ipv6
    }

    /// Canonical origin serialization (`scheme://host[:port]`, default port omitted).
    pub fn as_str(&self) -> &str {
        &self.origin
    }

    /// Canonical `host[:port]` authority (default port omitted).
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Standard TCP port for this origin's scheme (`80` or `443`).
    pub const fn default_port(&self) -> u16 {
        self.scheme.default_port()
    }
}

fn parse_authority(authority: &str) -> Option<(String, Option<u16>, bool, bool)> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let (ip_str, rest) = after_open.split_once(']')?;
        let addr = ip_str.parse::<Ipv6Addr>().ok()?;
        let port = parse_optional_port(rest)?;
        return Some((format_ipv6(addr), port, addr == Ipv6Addr::LOCALHOST, true));
    }
    if authority.contains('[') || authority.contains(']') {
        return None;
    }
    let (host_part, port) = match authority.split_once(':') {
        Some((host, port_raw)) => (host, Some(parse_port(port_raw)?)),
        None => (authority, None),
    };
    if host_part.is_empty() || host_part.len() > 253 {
        return None;
    }
    if let Ok(addr) = host_part.parse::<Ipv4Addr>() {
        return Some((addr.to_string(), port, addr == Ipv4Addr::LOCALHOST, false));
    }
    if !is_valid_ascii_hostname(host_part) {
        return None;
    }
    let lower = host_part.to_ascii_lowercase();
    let loopback = lower == "localhost";
    Some((lower, port, loopback, false))
}

fn format_ipv6(addr: Ipv6Addr) -> String {
    let segments = addr.segments();
    let mut best_start = None;
    let mut best_len = 1usize;
    let mut index = 0usize;
    while index < segments.len() {
        if segments[index] != 0 {
            index += 1;
            continue;
        }
        let start = index;
        while index < segments.len() && segments[index] == 0 {
            index += 1;
        }
        let len = index - start;
        if len > best_len {
            best_start = Some(start);
            best_len = len;
        }
    }
    let mut out = String::with_capacity(41);
    out.push('[');
    let mut i = 0usize;
    while i < segments.len() {
        if best_start == Some(i) {
            out.push_str("::");
            i += best_len;
            continue;
        }
        if i > 0 && best_start.is_none_or(|start| i != start + best_len) {
            out.push(':');
        }
        let _ = write!(out, "{:x}", segments[i]);
        i += 1;
    }
    out.push(']');
    out
}

fn parse_optional_port(rest: &str) -> Option<Option<u16>> {
    if rest.is_empty() {
        return Some(None);
    }
    let port_raw = rest.strip_prefix(':')?;
    Some(Some(parse_port(port_raw)?))
}

fn parse_port(raw: &str) -> Option<u16> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse::<u16>().ok().filter(|&port| port != 0)
}

fn is_valid_ascii_hostname(host: &str) -> bool {
    if host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    let mut last_label = "";
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return false;
        }
        last_label = label;
    }
    !is_numeric_or_hex_label(last_label)
}

fn is_numeric_or_hex_label(label: &str) -> bool {
    if label.bytes().all(|byte| byte.is_ascii_digit()) {
        return true;
    }
    label
        .strip_prefix("0x")
        .or_else(|| label.strip_prefix("0X"))
        .is_some_and(|hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_valid_http_and_https_origins() {
        let ipv4 = HttpOrigin::parse("http://127.0.0.1:4566/").unwrap();
        assert_eq!(ipv4.as_str(), "http://127.0.0.1:4566");
        assert_eq!(ipv4.host(), "127.0.0.1:4566");
        assert_eq!(ipv4.default_port(), 80);
        assert!(!ipv4.is_https());
        assert!(ipv4.is_loopback());
        assert!(!ipv4.is_ipv6());

        let default_http = HttpOrigin::parse("http://127.0.0.1:80").unwrap();
        assert_eq!(default_http.as_str(), "http://127.0.0.1");
        assert_eq!(default_http.host(), "127.0.0.1");

        let leading_zero_port = HttpOrigin::parse("http://127.0.0.1:0080").unwrap();
        assert_eq!(leading_zero_port.as_str(), "http://127.0.0.1");

        let default_https = HttpOrigin::parse("HTTPS://KMS.EXAMPLE:443/").unwrap();
        assert_eq!(default_https.as_str(), "https://kms.example");
        assert_eq!(default_https.host(), "kms.example");
        assert_eq!(default_https.default_port(), 443);
        assert!(default_https.is_https());
        assert!(!default_https.is_loopback());

        let http_443 = HttpOrigin::parse("http://127.0.0.1:443").unwrap();
        assert_eq!(http_443.as_str(), "http://127.0.0.1:443");
        assert_eq!(http_443.host(), "127.0.0.1:443");

        let ipv6 = HttpOrigin::parse("http://[0:0:0:0:0:0:0:1]:4566").unwrap();
        assert_eq!(ipv6.as_str(), "http://[::1]:4566");
        assert_eq!(ipv6.host(), "[::1]:4566");
        assert!(ipv6.is_loopback());
        assert!(ipv6.is_ipv6());

        let mapped_dotted = HttpOrigin::parse("https://[::ffff:127.0.0.1]:4443").unwrap();
        assert_eq!(mapped_dotted.as_str(), "https://[::ffff:7f00:1]:4443");
        assert_eq!(mapped_dotted.host(), "[::ffff:7f00:1]:4443");
        assert!(!mapped_dotted.is_loopback());
        assert!(mapped_dotted.is_ipv6());

        let mapped_hex = HttpOrigin::parse("https://[::ffff:7f00:1]:4443").unwrap();
        assert_eq!(mapped_hex, mapped_dotted);

        let upper_ipv6 = HttpOrigin::parse("https://[2001:DB8::A]:443").unwrap();
        assert_eq!(upper_ipv6.as_str(), "https://[2001:db8::a]");
        assert_eq!(upper_ipv6.host(), "[2001:db8::a]");

        let all_zeros = HttpOrigin::parse("https://[0:0:0:0:0:0:0:0]:8443").unwrap();
        assert_eq!(all_zeros.as_str(), "https://[::]:8443");

        let trailing_zeros = HttpOrigin::parse("https://[2001:db8:0:0:0:0:0:0]").unwrap();
        assert_eq!(trailing_zeros.as_str(), "https://[2001:db8::]");

        let tie_break = HttpOrigin::parse("https://[0:0:1:0:0:2:3:4]").unwrap();
        assert_eq!(tie_break.as_str(), "https://[::1:0:0:2:3:4]");

        let single_zero = HttpOrigin::parse("https://[1:0:2:0:0:3:0:4]").unwrap();
        assert_eq!(single_zero.as_str(), "https://[1:0:2::3:0:4]");

        let hex_first_label = HttpOrigin::parse("https://0x1.example").unwrap();
        assert_eq!(hex_first_label.as_str(), "https://0x1.example");
    }

    #[test]
    fn refuses_malformed_or_non_origin_inputs() {
        for bad in [
            "",
            "ec2.amazonaws.com",
            "ws://127.0.0.1:4566",
            "http://127.0.0.1:0",
            "https://kms.example:0",
            "http://[::1]:0",
            "http://127.0.0.1:65536",
            "http://localhost:",
            "http://[::1]:",
            "http://localhost.:4566",
            "http://0127.0.0.1:4566",
            "http://127.0.0.01:4566",
            "http://127.1:4566",
            "http://0x7f000001:4566",
            "http://2130706433:4566",
            "https://foo.0x",
            "http://[fe80::1%eth0]",
            "http://[fe80::1%25eth0]",
            "http://127.0.0.1:4566//",
            "http:///127.0.0.1",
            "http://127.0.0.1:4566/path",
            "http://127.0.0.1:4566?query=1",
            "http://127.0.0.1:4566#frag",
            "http://user@127.0.0.1:4566",
            "http://:pass@127.0.0.1:4566",
            "http://@127.0.0.1:4566",
            "http://127.0.0.1:4566\\injected",
            "http://127.0.0.1:4566\r\n",
            "https://my_host.internal",
            "https://b\u{00fc}cher.example",
            "https://-bad.example",
            "https://bad-.example",
            "https://bad..example",
        ] {
            assert_eq!(HttpOrigin::parse(bad), None, "{bad}");
        }
    }
}
