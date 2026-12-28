use url::{Host, Url};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageHosts {
    pages: Url,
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
    pub fn new(pages: Url) -> Self {
        Self { pages }
    }

    #[must_use]
    pub fn address_in(&self, link: &str) -> Option<String> {
        let shown = link.split('#').next().unwrap_or_default();
        let url = Url::parse(shown).ok()?;
        let Some(Host::Domain(host)) = url.host() else {
            return None;
        };
        let domain = self.pages.host_str()?;
        let plain = url.scheme() == self.pages.scheme()
            && url.port() == self.pages.port()
            && url.username().is_empty()
            && url.password().is_none();
        if !plain {
            return None;
        }
        let address = if host == domain {
            url.path().strip_prefix("/p/")?.trim_end_matches('/')
        } else {
            host.strip_suffix(domain)?.strip_suffix('.')?
        };
        is_address(address).then(|| address.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(pages: &str, link: &str) -> Option<String> {
        PageHosts::new(Url::parse(pages).unwrap()).address_in(link)
    }

    #[test]
    fn spec_pagebuild_011_a_link_is_of_the_pages_service_this_gateway_uses() {
        let trip = Some("trip-dana".to_owned());
        for (pages, link) in [
            ("https://nessa.page", "https://trip-dana.nessa.page/"),
            ("https://nessa.page/", "https://nessa.page:443/p/trip-dana"),
            ("http://localhost:8787", "http://trip-dana.localhost:8787/"),
        ] {
            assert_eq!(found(pages, link), trip, "{link}");
        }
        for (pages, link) in [
            ("https://nessa.page", "http://trip-dana.nessa.page/"),
            ("https://nessa.page", "https://trip-dana.nessa.page:8787/"),
            ("https://nessa.page", "http://trip-dana.localhost:8787/"),
            ("http://localhost:8787", "http://trip-dana.localhost/"),
            ("http://localhost:8787", "https://trip-dana.localhost:8787/"),
            ("http://localhost:8787", "https://trip-dana.nessa.page/"),
        ] {
            assert_eq!(found(pages, link), None, "{link}");
        }
    }
}
