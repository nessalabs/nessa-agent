use super::hex::decode_hex_32;
use serde::Deserialize;
use url::{Host, Url};

const RELEASED: &str = include_str!("../../../../protocol/defaults/nessa-cloud.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultsProblem {
    Malformed,
    Url,
    IssuerKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NessaCloudDefaults {
    pub web_url: Url,
    pub hooks_url: Url,
    pub devices_url: Url,
    pub pages_url: Url,
    pub service_url: Url,
    pub issuer_public_key: [u8; 32],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Described {
    web_url: String,
    hooks_url: String,
    devices_url: String,
    pages_url: String,
    service_url: String,
    issuer_public_key: String,
}

impl NessaCloudDefaults {
    pub fn released() -> Self {
        Self::parse(RELEASED.as_bytes()).expect("protocol/defaults/nessa-cloud.json is valid")
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, DefaultsProblem> {
        let described: Described =
            serde_json::from_slice(bytes).map_err(|_| DefaultsProblem::Malformed)?;
        Ok(Self {
            web_url: parse_service_base(&described.web_url)?,
            hooks_url: parse_service_base(&described.hooks_url)?,
            devices_url: parse_service_base(&described.devices_url)?,
            pages_url: parse_service_base(&described.pages_url)?,
            service_url: parse_service_base(&described.service_url)?,
            issuer_public_key: decode_hex_32(described.issuer_public_key.trim())
                .ok_or(DefaultsProblem::IssuerKey)?,
        })
    }

    pub fn hooks_origin(&self) -> String {
        origin_of(&self.hooks_url)
    }

    pub fn devices_origin(&self) -> String {
        origin_of(&self.devices_url)
    }
}

fn origin_of(base: &Url) -> String {
    base.as_str().trim_end_matches('/').to_owned()
}

pub fn parse_service_base(value: &str) -> Result<Url, DefaultsProblem> {
    let mut url = Url::parse(value).map_err(|_| DefaultsProblem::Url)?;
    let loopback = match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        None => false,
    };
    let scheme_ok = match url.scheme() {
        "https" => true,
        "http" => loopback,
        _ => false,
    };
    if !scheme_ok
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(DefaultsProblem::Url);
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url)
}
