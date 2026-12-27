use std::fmt;
use url::{Host, Url};

pub const MAX_DESTINATION_BYTES: usize = 2048;

#[derive(Clone, PartialEq, Eq)]
pub struct Destination(Url);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDestination;

impl Destination {
    pub fn parse(value: &str) -> Result<Self, InvalidDestination> {
        if value.len() > MAX_DESTINATION_BYTES || value.bytes().any(|b| b.is_ascii_control()) {
            return Err(InvalidDestination);
        }
        let url = Url::parse(value).map_err(|_| InvalidDestination)?;
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.port_or_known_default() != Some(443)
            || !matches!(url.host(), Some(Host::Domain(_)))
        {
            return Err(InvalidDestination);
        }
        Ok(Self(url))
    }

    pub fn expose_url(&self) -> &Url {
        &self.0
    }
}

impl fmt::Debug for Destination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Destination([REDACTED])")
    }
}
