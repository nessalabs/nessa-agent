use std::fmt;

use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressProblem {
    NotAnOrigin,
    NotEncrypted,
}

impl fmt::Display for AddressProblem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::NotAnOrigin => "the service's address is not a scheme, a host and a port",
            Self::NotEncrypted => "the service's address needs https outside this computer",
        })
    }
}

impl std::error::Error for AddressProblem {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceAddress {
    origin: String,
    base: Url,
}

impl ServiceAddress {
    pub fn read(text: &str) -> Result<Self, AddressProblem> {
        let base = Url::parse(text).map_err(|_| AddressProblem::NotAnOrigin)?;
        let origin = base.origin().ascii_serialization();
        let host = base.host_str().ok_or(AddressProblem::NotAnOrigin)?;
        let is_plain_host = host
            .bytes()
            .all(|one| matches!(one, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-'));
        if text.strip_suffix('/').unwrap_or(text) != origin || !is_plain_host || host.len() > 253 {
            return Err(AddressProblem::NotAnOrigin);
        }
        match base.scheme() {
            "https" => {}
            "http" if matches!(host, "localhost" | "127.0.0.1") => {}
            _ => return Err(AddressProblem::NotEncrypted),
        }
        Ok(Self { origin, base })
    }

    pub fn as_str(&self) -> &str {
        &self.origin
    }

    pub(crate) fn base(&self) -> &Url {
        &self.base
    }
}

impl fmt::Display for ServiceAddress {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_cloudcall_001_only_an_origin_is_an_address() {
        for (text, origin) in [
            ("https://cloud.example", "https://cloud.example"),
            ("https://cloud.example/", "https://cloud.example"),
            ("https://cloud.example:8443", "https://cloud.example:8443"),
            ("http://127.0.0.1:8787", "http://127.0.0.1:8787"),
            ("http://localhost:8787", "http://localhost:8787"),
        ] {
            assert_eq!(ServiceAddress::read(text).unwrap().as_str(), origin);
        }
        for text in [
            "",
            "cloud.example",
            "https://cloud.example/api",
            "https://cloud.example?x=1",
            "https://someone@cloud.example",
            "https://Cloud.example",
            "https://cloud.example:443",
            "https://[::1]:8787",
        ] {
            assert_eq!(
                ServiceAddress::read(text),
                Err(AddressProblem::NotAnOrigin),
                "{text}"
            );
        }
        for text in ["http://cloud.example", "http://127.0.0.1.example"] {
            assert_eq!(
                ServiceAddress::read(text),
                Err(AddressProblem::NotEncrypted),
                "{text}"
            );
        }
    }
}
