//! Page addresses and the site a tab publication may carry.
//!
//! A [`PageUrl`] is a page the person opened, query and fragment included.
//! A [`PublishedSite`] is what an agent is shown: the same kind of address
//! with no query and no fragment. A [`ConcreteHost`] is one host and port a
//! caller asks the policy hook about. It is not a pattern.

use std::fmt;

/// Why a page address was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageError {
    /// The text is not an address with a host.
    Address,
    /// The scheme is not `http` or `https`.
    Scheme,
    /// The address carries a username or password.
    Userinfo,
    /// A published site included a query.
    Query,
    /// A published site included a fragment.
    Fragment,
}

impl fmt::Display for PageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Address => "page address",
            Self::Scheme => "page scheme",
            Self::Userinfo => "page userinfo",
            Self::Query => "page query",
            Self::Fragment => "page fragment",
        })
    }
}

impl std::error::Error for PageError {}

fn http_url(text: &str) -> Result<url::Url, PageError> {
    let url = url::Url::parse(text).map_err(|_| PageError::Address)?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(PageError::Scheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(PageError::Userinfo);
    }
    if url.host_str().is_none() {
        return Err(PageError::Address);
    }
    Ok(url)
}

/// An `http` or `https` page, including its query and fragment.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct PageUrl(url::Url);

impl PageUrl {
    /// Parse an `http` or `https` address that has a host and no userinfo.
    pub fn parse(text: &str) -> Result<Self, PageError> {
        http_url(text).map(Self)
    }

    /// The address as a URL string.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// The site published for a tab: an `http` or `https` address with no query and no fragment.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct PublishedSite(url::Url);

impl PublishedSite {
    /// Parse a site. A query or a fragment is rejected, not stripped.
    pub fn parse(text: &str) -> Result<Self, PageError> {
        let url = http_url(text)?;
        if url.query().is_some() {
            return Err(PageError::Query);
        }
        if url.fragment().is_some() {
            return Err(PageError::Fragment);
        }
        Ok(Self(url))
    }

    /// The site of `page`, with the query and the fragment removed.
    pub fn from_page(page: &PageUrl) -> Self {
        let mut url = page.0.clone();
        url.set_query(None);
        url.set_fragment(None);
        Self(url)
    }

    /// The site as a URL string.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The host, without a port.
    pub fn host(&self) -> &str {
        self.0.host_str().expect("a published site has a host")
    }

    /// `http` or `https`.
    pub fn scheme(&self) -> &str {
        self.0.scheme()
    }

    /// Whether the address names a port other than the scheme's default.
    pub fn has_explicit_port(&self) -> bool {
        self.0.port().is_some()
    }

    /// The host a site grant can name. Absent when the address has an explicit port.
    pub fn grant_host(&self) -> Option<&str> {
        if self.has_explicit_port() {
            None
        } else {
            Some(self.host())
        }
    }

    /// Same scheme and host, and neither address has an explicit port.
    ///
    /// The path may differ. A query or a fragment cannot: a published site has neither.
    pub fn same_origin(&self, other: &Self) -> bool {
        self.scheme() == other.scheme()
            && self.host() == other.host()
            && !self.has_explicit_port()
            && !other.has_explicit_port()
    }
}

/// Why a concrete host was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostError {
    /// The host is empty, too long, not ASCII, or not a single host.
    Host,
    /// The port is zero.
    Port,
}

impl fmt::Display for HostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Host => "concrete host",
            Self::Port => "concrete port",
        })
    }
}

impl std::error::Error for HostError {}

/// One host and port.
///
/// A pattern character is rejected, so this value cannot stand in for an allowlist.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ConcreteHost {
    host: String,
    port: u16,
}

impl ConcreteHost {
    /// A host of at most 253 ASCII characters and a port from 1 to 65535.
    ///
    /// `*`, a slash, a query, a fragment, a colon, and whitespace are rejected.
    pub fn new(host: &str, port: u16) -> Result<Self, HostError> {
        if host.is_empty() || host.len() > 253 || !host.is_ascii() {
            return Err(HostError::Host);
        }
        let reserved = |byte: u8| {
            byte.is_ascii_whitespace()
                || matches!(byte, b'/' | b'?' | b'#' | b'@' | b'*' | b'\\' | b':')
        };
        if host.bytes().any(reserved) {
            return Err(HostError::Host);
        }
        if port == 0 {
            return Err(HostError::Port);
        }
        Ok(Self {
            host: host.to_string(),
            port,
        })
    }

    /// The host text, as it was given.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port.
    pub fn port(&self) -> u16 {
        self.port
    }
}
