use url::{Host, Url};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageHosts {
    domain: String,
}

fn is_address(text: &str) -> bool {
    let whole = (5..=63).contains(&text.len());
    let plain = text
        .bytes()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'));
    let ends = !text.starts_with('-') && !text.ends_with('-');
    let shape = text.contains('-') || text.len() == 12;
    whole && plain && ends && shape
}

impl PageHosts {
    #[must_use]
    pub fn new(domain: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
        }
    }

    #[must_use]
    pub fn address_in(&self, link: &str) -> Option<String> {
        let shown = link.split('#').next().unwrap_or_default();
        let url = Url::parse(shown).ok()?;
        let Some(Host::Domain(host)) = url.host() else {
            return None;
        };
        let plain = url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none();
        if !plain {
            return None;
        }
        let address = if host == self.domain {
            url.path().strip_prefix("/p/")?.trim_end_matches('/')
        } else {
            host.strip_suffix(self.domain.as_str())?.strip_suffix('.')?
        };
        is_address(address).then(|| address.to_owned())
    }
}
