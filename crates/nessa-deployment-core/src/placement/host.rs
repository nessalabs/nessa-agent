use super::PlacementValueError;
use crate::DeploymentId;

pub const MAX_HOST_BYTES: usize = 253;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HostName(Box<str>);

impl HostName {
    pub fn new(value: impl Into<String>) -> Result<Self, PlacementValueError> {
        let value = value.into();
        if value.is_empty() || value.len() > MAX_HOST_BYTES {
            return Err(PlacementValueError::NotAHost);
        }
        let label = |label: &str| {
            let bytes = label.as_bytes();
            !bytes.is_empty()
                && bytes.len() <= 63
                && bytes[0] != b'-'
                && bytes[bytes.len() - 1] != b'-'
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        };
        let numeric = |label: &str| label.bytes().all(|byte| byte.is_ascii_digit());
        if !value.split('.').all(label) || value.rsplit('.').next().is_some_and(numeric) {
            return Err(PlacementValueError::NotAHost);
        }
        Ok(Self(value.into_boxed_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RouteKeyCore<D, H> {
    Deployment(D),
    Host(H),
    NativeKey([u8; 32]),
}

pub type RouteKey = RouteKeyCore<DeploymentId, HostName>;

impl<D, H> RouteKeyCore<D, H> {
    pub fn native_text(key: &[u8; 32]) -> String {
        key.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn native_bytes(text: &str) -> Result<[u8; 32], PlacementValueError> {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        };
        let bytes = text.as_bytes();
        if bytes.len() != 64 {
            return Err(PlacementValueError::NotAKey);
        }
        let mut key = [0u8; 32];
        for (index, pair) in bytes.chunks_exact(2).enumerate() {
            key[index] = digit(pair[0])
                .zip(digit(pair[1]))
                .map(|(high, low)| high << 4 | low)
                .ok_or(PlacementValueError::NotAKey)?;
        }
        Ok(key)
    }
}

fn is_port(text: &str) -> bool {
    let digits = (1..=5).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
    digits && !text.starts_with('0') && text.parse::<u16>().is_ok()
}

pub fn key_for_host(raw: &str, domain: &HostName) -> Option<RouteKey> {
    let host = match raw.rsplit_once(':') {
        Some((host, port)) if is_port(port) => host,
        Some(_) => return None,
        None => raw,
    };
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let name = HostName::new(host).ok()?;
    let label = name
        .as_str()
        .strip_suffix(domain.as_str())
        .and_then(|rest| rest.strip_suffix('.'));
    match label.map(DeploymentId::new) {
        Some(Ok(deployment)) => Some(RouteKey::Deployment(deployment)),
        _ => Some(RouteKey::Host(name)),
    }
}

pub fn alias_allowed(alias: &HostName, domain: &HostName) -> bool {
    !alias
        .as_str()
        .strip_suffix(domain.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_is_lowercase_labels_and_not_an_address() {
        for good in [
            "a",
            "acme.cells.example",
            "a-b.c1",
            "xn--bcher-kva.example",
            "7.a",
        ] {
            assert!(HostName::new(good).is_ok(), "{good}");
        }
        let long = format!("{}.b", "a".repeat(64));
        let most = vec!["a".repeat(63); 4].join(".");
        for bad in [
            "",
            ".",
            "a.",
            ".a",
            "a..b",
            "A.b",
            "-a.b",
            "a-.b",
            "a b",
            "a:1",
            "a_b",
            "10.0.0.1",
            "a.7",
            "7",
            "\u{212a}.b",
            &long,
            &most,
        ] {
            assert!(HostName::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_host_under_the_domain_names_its_deployment_and_nothing_else_does() {
        let domain = HostName::new("cells.example").unwrap();
        let deployment = |id: &str| Some(RouteKey::Deployment(DeploymentId::new(id).unwrap()));
        let host = |name: &str| Some(RouteKey::Host(HostName::new(name).unwrap()));
        let key = |raw: &str| key_for_host(raw, &domain);
        assert_eq!(key("acme.cells.example"), deployment("acme"));
        assert_eq!(key("ACME.Cells.Example.:443"), deployment("acme"));
        assert_eq!(key("acme.cells.example:65535"), deployment("acme"));
        assert_eq!(key("cells.example"), host("cells.example"));
        assert_eq!(key("a.b.cells.example"), host("a.b.cells.example"));
        assert_eq!(key("acmecells.example"), host("acmecells.example"));
        assert_eq!(key("chat.acme.com"), host("chat.acme.com"));
        for bad in [
            "",
            "[::1]:443",
            "acme.cells.example:",
            "\u{212a}.cells.example",
            "acme.cells.example:65536",
            "acme.cells.example:0",
            "acme.cells.example:0443",
            "acme.cells.example:000000443",
            "acme.cells.example:+443",
            "acme.cells.example:99999999",
            "acme.cells.example..",
            " acme.cells.example",
            "acme.cells.example:443:443",
            "acme.cells.example.:",
            "10.0.0.1",
            "10.0.0.1:443",
            "user@acme.cells.example",
        ] {
            assert_eq!(key(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_alias_is_never_at_or_under_the_routing_domain() {
        let domain = HostName::new("cells.example").unwrap();
        let allowed = |host: &str| alias_allowed(&HostName::new(host).unwrap(), &domain);
        assert!(allowed("chat.acme.com"));
        assert!(allowed("acmecells.example"));
        assert!(allowed("example"));
        assert!(!allowed("cells.example"));
        assert!(!allowed("beta.cells.example"));
        assert!(!allowed("a.b.cells.example"));
    }
}
