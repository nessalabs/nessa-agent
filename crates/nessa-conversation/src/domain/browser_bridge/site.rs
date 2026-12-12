//! One site a browser rule or grant names: a host, nothing else.

/// A site host, such as `wiki.corp.example`.
///
/// The text is the host and only the host. A scheme, a port, a path, a
/// query, or a single label is not a site.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site(String);

impl Site {
    /// The longest host this grant stores, in bytes.
    pub const MAX_BYTES: usize = 253;

    /// `text` when it is exactly one host of at least two labels.
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty() || text.len() > Self::MAX_BYTES || !text.is_ascii() {
            return None;
        }
        let parsed = url::Url::parse(&format!("https://{text}")).ok()?;
        if parsed.host_str() != Some(text)
            || parsed.port().is_some()
            || parsed.path() != "/"
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return None;
        }
        if !matches!(parsed.host(), Some(url::Host::Domain(_))) {
            return None;
        }
        let labels: Vec<&str> = text.split('.').collect();
        if labels.len() < 2 || !labels.iter().copied().all(label) {
            return None;
        }
        Some(Self(text.to_owned()))
    }

    /// The host, as it was parsed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn label(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    let edge = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    edge(bytes[0])
        && edge(bytes[bytes.len() - 1])
        && bytes.iter().all(|byte| edge(*byte) || *byte == b'-')
}
