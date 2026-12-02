use crate::core::trusted_origin::numeric_loopback_authority;
use axum::http::{header, HeaderMap};

const SECURE_COOKIE: &str = "__Host-nessa-session";
const LOCAL_COOKIE_PREFIX: &str = "nessa-local-session-";

/// The page a cookie-authenticated request came from, admitted only when its
/// `Origin` is exactly `scheme://` followed by the request's own loopback
/// `Host`: the one test that tells the page this gateway served from any
/// other page the browser attaches the cookie for
/// (docs/state/services/host/startup/browser-login-claim.md).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageOrigin {
    origin: String,
    cookie: String,
    secure: bool,
}

impl PageOrigin {
    pub fn of(headers: &HeaderMap) -> Option<Self> {
        let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
        let host = headers.get(header::HOST)?.to_str().ok()?;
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
        Some(Self {
            origin: origin.to_owned(),
            cookie,
            secure,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.origin
    }

    /// The session cookie this page's request carries: exactly one, holding
    /// a 64-character hexadecimal session id.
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

/// A static `GET` (the page and its assets) is answered only for a numeric
/// loopback `Host`, so a page whose own name was rebound to this address is
/// not, and the page lives where its cookie session may connect.
pub fn loopback_host(headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .and_then(numeric_loopback_authority)
        .is_some()
}
