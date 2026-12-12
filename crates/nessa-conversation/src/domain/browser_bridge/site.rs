#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site(String);

impl Site {
    pub const MAX_BYTES: usize = 253;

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
        let Some(url::Host::Domain(name)) = parsed.host() else {
            return None;
        };
        if names_loopback(name) {
            return None;
        }
        let labels: Vec<&str> = text.split('.').collect();
        if labels.len() < 2 || !labels.iter().copied().all(label) {
            return None;
        }
        Some(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn names_loopback(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    name == "localhost" || name.ends_with(".localhost")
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

#[cfg(test)]
#[path = "../../../tests/conversation/browser_site.rs"]
mod browser_site;
