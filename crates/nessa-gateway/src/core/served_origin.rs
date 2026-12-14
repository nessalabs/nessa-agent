use crate::browser_session::domain::value_objects::BrowserSessionOrigin;
use axum::http::{header, HeaderMap, HeaderValue};

const SECURE_COOKIE: &str = "__Host-nessa-session";
const LOCAL_COOKIE_PREFIX: &str = "nessa-local-session-";
const DESKTOP_SHELL: &str = "tauri://localhost";
const HSTS: &str = "max-age=31536000";
const WINDOW_QUERY: &str = "/?gateway";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicOrigin {
    origin: Box<str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicOriginError {
    NotHttps,
    NotCanonical,
    AddressHost,
    HasUserinfo,
    HasPath,
    Unparseable,
}

impl std::fmt::Display for PublicOriginError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotHttps => "it must use https",
            Self::NotCanonical => {
                "it must be written exactly as a browser sends it: lower case, no trailing slash, no :443"
            }
            Self::AddressHost => "it must name a DNS host, not an address or localhost",
            Self::HasUserinfo => "it must not carry a user name or password",
            Self::HasPath => "it must have no path, query or fragment",
            Self::Unparseable => "it is not a URL",
        })
    }
}

impl PublicOrigin {
    pub fn parse(value: &str) -> Result<Self, PublicOriginError> {
        let url = url::Url::parse(value).map_err(|_| PublicOriginError::Unparseable)?;
        if url.scheme() != "https" {
            return Err(PublicOriginError::NotHttps);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(PublicOriginError::HasUserinfo);
        }
        match url.host() {
            Some(url::Host::Domain(name)) if !names_localhost(name) => {}
            Some(_) => return Err(PublicOriginError::AddressHost),
            None => return Err(PublicOriginError::Unparseable),
        }
        if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
            return Err(PublicOriginError::HasPath);
        }
        if url.origin().ascii_serialization() != value {
            return Err(PublicOriginError::NotCanonical);
        }
        Ok(Self {
            origin: value.into(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.origin
    }

    pub fn authority(&self) -> &str {
        &self.origin["https://".len()..]
    }

    pub fn socket(&self) -> String {
        format!("wss://{}", self.authority())
    }

    pub fn window_return(&self) -> String {
        format!("{}{WINDOW_QUERY}", self.origin)
    }

    fn names(&self, host: &str) -> bool {
        host.eq_ignore_ascii_case(self.authority())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ServedOrigin {
    #[default]
    Loopback,
    Public(PublicOrigin),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BearerOrigin {
    Native,
    Cross(HeaderValue),
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageOrigin {
    origin: String,
    cookie: String,
    secure: bool,
}

impl PageOrigin {
    pub fn as_str(&self) -> &str {
        &self.origin
    }

    pub fn cookie<'h>(&self, headers: &'h HeaderMap) -> Option<&'h str> {
        let mut matches = headers
            .get(header::COOKIE)?
            .to_str()
            .ok()?
            .split(';')
            .filter_map(|pair| pair.trim().split_once('='))
            .filter(|(name, _)| *name == self.cookie);
        let (_, value) = matches.next()?;
        if matches.next().is_some()
            || value.len() != 64
            || !value.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return None;
        }
        Some(value)
    }

    pub fn set_cookie(&self, value: &str, max_age: u64) -> String {
        let secure = if self.secure { "; Secure" } else { "" };
        format!(
            "{}={value}; Path=/; HttpOnly{secure}; SameSite=Strict; Max-Age={max_age}",
            self.cookie
        )
    }
}

impl From<Option<PublicOrigin>> for ServedOrigin {
    fn from(origin: Option<PublicOrigin>) -> Self {
        origin.map_or(Self::Loopback, Self::Public)
    }
}

impl ServedOrigin {
    pub fn admits_host(&self, headers: &HeaderMap) -> bool {
        match self {
            Self::Loopback => true,
            Self::Public(origin) => host(headers).is_some_and(|host| origin.names(host)),
        }
    }

    pub fn page_host<'h>(&self, headers: &'h HeaderMap) -> Option<&'h str> {
        let host = host(headers)?;
        match self {
            Self::Loopback => numeric_loopback_authority(host).map(|_| host),
            Self::Public(origin) => origin.names(host).then_some(host),
        }
    }

    pub fn page_origin(&self, headers: &HeaderMap) -> Option<PageOrigin> {
        let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
        let host = host(headers)?;
        match self {
            Self::Loopback => {
                let (scheme, authority) = origin.split_once("://")?;
                if authority != host {
                    return None;
                }
                let port = numeric_loopback_authority(host)?;
                let (cookie, secure) = match scheme {
                    "http" => (
                        format!("{LOCAL_COOKIE_PREFIX}{}", port.unwrap_or(80)),
                        false,
                    ),
                    "https" => (SECURE_COOKIE.to_owned(), true),
                    _ => return None,
                };
                Some(PageOrigin {
                    origin: origin.to_owned(),
                    cookie,
                    secure,
                })
            }
            Self::Public(public) => {
                (origin == public.as_str() && public.names(host)).then(|| PageOrigin {
                    origin: origin.to_owned(),
                    cookie: SECURE_COOKIE.to_owned(),
                    secure: true,
                })
            }
        }
    }

    pub fn bearer(&self, headers: &HeaderMap) -> BearerOrigin {
        let Some(origin) = headers.get(header::ORIGIN) else {
            return BearerOrigin::Native;
        };
        let admitted = origin.to_str().is_ok_and(|value| {
            is_local_origin(value)
                || matches!(self, Self::Public(public) if value == public.as_str())
        });
        if admitted {
            BearerOrigin::Cross(origin.clone())
        } else {
            BearerOrigin::Refused
        }
    }

    pub fn admits_session_origin(&self, origin: &BrowserSessionOrigin) -> bool {
        match self {
            Self::Loopback => is_local_origin(origin.as_str()),
            Self::Public(public) => origin.as_str() == public.as_str(),
        }
    }

    pub fn socket_source(&self, page_host: &str) -> String {
        match self {
            Self::Loopback => format!("ws://{page_host}"),
            Self::Public(public) => public.socket(),
        }
    }

    pub fn hsts(&self) -> Option<HeaderValue> {
        match self {
            Self::Loopback => None,
            Self::Public(_) => Some(HeaderValue::from_static(HSTS)),
        }
    }

    pub fn named_loopback_port(&self, headers: &HeaderMap) -> Option<String> {
        if !matches!(self, Self::Loopback) {
            return None;
        }
        let host = host(headers)?;
        let port = loopback_authority(host)?;
        host.starts_with("localhost")
            .then(|| port.map(|port| format!(":{port}")).unwrap_or_default())
    }
}

fn names_localhost(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    name == "localhost" || name.ends_with(".localhost")
}

fn host(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::HOST)?.to_str().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopbackOrigin {
    origin: String,
    ipv6: bool,
}

impl LoopbackOrigin {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty()
            || raw.bytes().any(|byte| {
                byte == b'@'
                    || byte == b'\\'
                    || byte.is_ascii_control()
                    || byte.is_ascii_whitespace()
            })
        {
            return None;
        }
        if raw.trim_end_matches('/').ends_with(':') {
            return None;
        }
        let parsed = url::Url::parse(raw).ok()?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return None;
        }
        let host = parsed.host_str()?;
        let authority = match parsed.port() {
            Some(0) => return None,
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        };
        loopback_authority(&authority)?;
        Some(Self {
            origin: parsed.origin().ascii_serialization(),
            ipv6: host == "[::1]",
        })
    }

    pub fn as_str(&self) -> &str {
        &self.origin
    }

    pub fn is_ipv6(&self) -> bool {
        self.ipv6
    }
}

fn is_local_origin(origin: &str) -> bool {
    if origin == DESKTOP_SHELL {
        return true;
    }
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .and_then(loopback_authority)
        .is_some()
}

fn loopback_authority(authority: &str) -> Option<Option<u16>> {
    authority_on(&["127.0.0.1", "localhost", "[::1]"], authority)
}

fn numeric_loopback_authority(authority: &str) -> Option<Option<u16>> {
    authority_on(&["127.0.0.1", "[::1]"], authority)
}

fn authority_on(hosts: &[&str], authority: &str) -> Option<Option<u16>> {
    hosts.iter().find_map(|host| {
        if authority == *host {
            return Some(None);
        }
        let port = authority.strip_prefix(host)?.strip_prefix(':')?;
        if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        port.parse::<u16>().ok().map(Some)
    })
}

#[cfg(test)]
#[path = "../../tests/core/served_origin.rs"]
mod tests;
