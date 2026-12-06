use super::PlacementValueError;
use nessa_deployment::DeploymentId;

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
        if !value.split('.').all(label) {
            return Err(PlacementValueError::NotAHost);
        }
        Ok(Self(value.into_boxed_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RouteKey {
    Deployment(DeploymentId),
    Host(HostName),
    NativeKey([u8; 32]),
}

pub fn key_for_host(raw: &str, domain: &HostName) -> Option<RouteKey> {
    let host = match raw.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            host
        }
        _ => raw,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_is_lowercase_labels() {
        for good in ["a", "acme.cells.example", "a-b.c1", "xn--bcher-kva.example"] {
            assert!(HostName::new(good).is_ok(), "{good}");
        }
        let long = format!("{}.b", "a".repeat(64));
        let most = vec!["a".repeat(63); 4].join(".");
        for bad in [
            "", ".", "a.", ".a", "a..b", "A.b", "-a.b", "a-.b", "a b", "a:1", "a_b", &long, &most,
        ] {
            assert!(HostName::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_host_under_the_domain_names_its_deployment_and_nothing_else_does() {
        let domain = HostName::new("cells.example").unwrap();
        let deployment = |id: &str| Some(RouteKey::Deployment(DeploymentId::new(id).unwrap()));
        let host = |name: &str| Some(RouteKey::Host(HostName::new(name).unwrap()));
        assert_eq!(
            key_for_host("acme.cells.example", &domain),
            deployment("acme")
        );
        assert_eq!(
            key_for_host("ACME.Cells.Example.:443", &domain),
            deployment("acme")
        );
        assert_eq!(
            key_for_host("cells.example", &domain),
            host("cells.example")
        );
        assert_eq!(
            key_for_host("a.b.cells.example", &domain),
            host("a.b.cells.example")
        );
        assert_eq!(
            key_for_host("acmecells.example", &domain),
            host("acmecells.example")
        );
        assert_eq!(
            key_for_host("chat.acme.com", &domain),
            host("chat.acme.com")
        );
        assert_eq!(key_for_host("[::1]:443", &domain), None);
        assert_eq!(key_for_host("acme.cells.example:", &domain), None);
        assert_eq!(key_for_host("", &domain), None);
    }
}
