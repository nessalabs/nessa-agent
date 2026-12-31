use std::num::NonZeroU16;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http::header::{ACCEPT_ENCODING, CONNECTION, CONTENT_LENGTH, EXPECT, HOST};
use http::uri::PathAndQuery;
use http::{HeaderMap, HeaderName, HeaderValue, Method};
use nessa_contract_desk::shapes::{LocalPageHeader, LocalPagesRequestParams};

const LONGEST_SENT: usize = 32 * 1024;
const LONGEST_PATH: usize = 8 * 1024;
const MOST_HEADERS: usize = 64;
const OF_ONE_CONNECTION: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRequest {
    port: NonZeroU16,
    method: Method,
    path: PathAndQuery,
    headers: HeaderMap,
    left_out: Vec<String>,
    body: Vec<u8>,
}

impl PageRequest {
    pub fn read(asked: LocalPagesRequestParams) -> Option<Self> {
        let port = u16::try_from(asked.port).ok().and_then(NonZeroU16::new)?;
        if !asked.path.starts_with('/') || asked.path.len() > LONGEST_PATH {
            return None;
        }
        let path = PathAndQuery::try_from(asked.path).ok()?;
        let method = Method::from_bytes(asked.method.as_str().as_bytes()).ok()?;
        let body = asked.body.unwrap_or_default();
        let body = STANDARD.decode(body).ok()?;
        if body.len() > LONGEST_SENT {
            return None;
        }
        let headers = asked_headers(asked.headers)?;
        let sent = sent(&headers, port)?;
        let left_out = headers
            .keys()
            .filter(|name| headers.get_all(*name) != sent.get_all(*name))
            .map(|name| name.as_str().to_owned())
            .collect();
        Some(Self {
            port,
            method,
            path,
            headers: sent,
            left_out,
            body,
        })
    }

    pub fn port(&self) -> u16 {
        self.port.get()
    }

    pub fn method(&self) -> &Method {
        &self.method
    }

    pub fn path(&self) -> &PathAndQuery {
        &self.path
    }

    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    pub fn left_out(&self) -> &[String] {
        &self.left_out
    }

    pub fn into_body(self) -> Vec<u8> {
        self.body
    }
}

fn asked_headers(asked: Vec<LocalPageHeader>) -> Option<HeaderMap> {
    if asked.len() > MOST_HEADERS {
        return None;
    }
    let mut headers = HeaderMap::with_capacity(asked.len());
    for LocalPageHeader { name, value } in asked {
        let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
        headers.append(name, value_of(&value)?);
    }
    Some(headers)
}

fn sent(asked: &HeaderMap, port: NonZeroU16) -> Option<HeaderMap> {
    let mut headers = asked.clone();
    without_the_connections_own(&mut headers);
    for name in [CONTENT_LENGTH, EXPECT] {
        headers.remove(name);
    }
    headers.insert(
        HOST,
        HeaderValue::try_from(format!("localhost:{port}")).ok()?,
    );
    headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    Some(headers)
}

fn value_of(text: &str) -> Option<HeaderValue> {
    let bytes: Option<Vec<u8>> = text
        .chars()
        .map(|letter| u8::try_from(letter).ok())
        .collect();
    HeaderValue::from_bytes(&bytes?).ok()
}

pub(super) fn without_the_connections_own(headers: &mut HeaderMap) {
    let named: Vec<HeaderName> = headers
        .get_all(CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|names| names.split(','))
        .filter_map(|name| HeaderName::from_bytes(name.trim().as_bytes()).ok())
        .collect();
    for name in named {
        headers.remove(name);
    }
    for name in OF_ONE_CONNECTION {
        headers.remove(name);
    }
}

#[cfg(test)]
mod tests;
