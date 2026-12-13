use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::PatternError;

/// Longest host pattern text accepted before parsing.
pub const MAX_HOST_INPUT_BYTES: usize = 1024;

/// Longest ASCII DNS name, in bytes, after IDNA.
pub const MAX_DNS_BYTES: usize = 253;

/// Longest DNS label, in bytes.
pub const MAX_LABEL_BYTES: usize = 63;

/// One host after case folding, IDNA, and IP canonicalization.
///
/// An IPv4-mapped IPv6 address is stored as the IPv4 address. A single
/// trailing dot is the DNS absolute form and is not stored.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EndpointHost {
    kind: HostKind,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
enum HostKind {
    Dns(Box<str>),
    Ip(IpAddr),
}

impl EndpointHost {
    /// Parse one host. The text has no scheme, path, userinfo, wildcard, or port.
    pub fn parse(input: &str) -> Result<Self, PatternError> {
        if input.is_empty() || input.len() > MAX_HOST_INPUT_BYTES || token_break(input) {
            return Err(PatternError::Malformed);
        }
        normalize_token(input)
    }

    /// The DNS name when this host is not an IP address.
    pub fn dns(&self) -> Option<&str> {
        match &self.kind {
            HostKind::Dns(name) => Some(name),
            HostKind::Ip(_) => None,
        }
    }

    /// The IP address when this host is not a DNS name.
    pub fn ip(&self) -> Option<IpAddr> {
        match &self.kind {
            HostKind::Ip(addr) => Some(*addr),
            HostKind::Dns(_) => None,
        }
    }
}

impl fmt::Display for EndpointHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            HostKind::Dns(name) => formatter.write_str(name),
            HostKind::Ip(addr) => write!(formatter, "{addr}"),
        }
    }
}

fn token_break(text: &str) -> bool {
    text.chars()
        .any(|character| character.is_control() || character.is_whitespace())
}

fn normalize_token(token: &str) -> Result<EndpointHost, PatternError> {
    if let Some(inside) = bracketed(token)? {
        return ipv6(inside);
    }
    let token = strip_one_trailing_dot(token)?;
    if token.contains(':') {
        return ipv6(token);
    }
    if let Ok(addr) = token.parse::<Ipv4Addr>() {
        return Ok(EndpointHost {
            kind: HostKind::Ip(IpAddr::V4(addr)),
        });
    }
    dns(token)
}

fn bracketed(token: &str) -> Result<Option<&str>, PatternError> {
    if !token.starts_with('[') && !token.contains('[') && !token.contains(']') {
        return Ok(None);
    }
    let Some(inside) = token
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    else {
        return Err(PatternError::Malformed);
    };
    if inside.is_empty() || inside.contains('[') || inside.contains(']') {
        return Err(PatternError::Malformed);
    }
    Ok(Some(inside))
}

fn strip_one_trailing_dot(token: &str) -> Result<&str, PatternError> {
    match token.strip_suffix('.') {
        Some(rest) if rest.is_empty() || rest.ends_with('.') => Err(PatternError::NotAHost),
        Some(rest) => Ok(rest),
        None => Ok(token),
    }
}

fn ipv6(text: &str) -> Result<EndpointHost, PatternError> {
    let addr: Ipv6Addr = text.parse().map_err(|_| PatternError::NotAHost)?;
    let ip = match addr.to_ipv4_mapped() {
        Some(v4) => IpAddr::V4(v4),
        None => IpAddr::V6(addr),
    };
    Ok(EndpointHost {
        kind: HostKind::Ip(ip),
    })
}

fn dns(token: &str) -> Result<EndpointHost, PatternError> {
    if token.is_empty() || token.starts_with('.') || token.ends_with('.') || token.contains("..") {
        return Err(PatternError::NotAHost);
    }
    let ascii = idna::domain_to_ascii(token)
        .map_err(|_| PatternError::NotAHost)?
        .to_ascii_lowercase();
    if ascii.is_empty() || ascii.len() > MAX_DNS_BYTES {
        return Err(PatternError::NotAHost);
    }
    if !ascii.split('.').all(label_ok) {
        return Err(PatternError::NotAHost);
    }
    if ascii
        .rsplit('.')
        .next()
        .is_some_and(|label| label.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(PatternError::NotAHost);
    }
    Ok(EndpointHost {
        kind: HostKind::Dns(ascii.into_boxed_str()),
    })
}

fn label_ok(label: &str) -> bool {
    let bytes = label.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_LABEL_BYTES
        && bytes[0] != b'-'
        && bytes[bytes.len() - 1] != b'-'
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

pub(crate) fn dns_under(host: &str, suffix: &str) -> bool {
    host.strip_suffix(suffix)
        .and_then(|head| head.strip_suffix('.'))
        .is_some_and(|head| !head.is_empty())
}
