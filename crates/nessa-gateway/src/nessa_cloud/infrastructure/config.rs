use serde::Deserialize;
use url::Url;

use crate::nessa_cloud::application::CloudEndpoint;
use crate::nessa_cloud::domain::{GatewayPublicKey, IssuerPublicKey, SignInProvider};

const RELEASED: &str = include_str!("../../../../../protocol/defaults/nessa-cloud.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NessaCloudConfigProblem {
    Malformed,
    Url,
    IssuerKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NessaCloudConfig {
    pub web_url: Url,
    pub hooks_url: Url,
    pub issuer_public_key: IssuerPublicKey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Described {
    web_url: String,
    hooks_url: String,
    issuer_public_key: String,
}

impl NessaCloudConfig {
    pub fn released() -> Self {
        Self::parse(RELEASED.as_bytes()).expect("protocol/defaults/nessa-cloud.json is valid")
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, NessaCloudConfigProblem> {
        let described: Described =
            serde_json::from_slice(bytes).map_err(|_| NessaCloudConfigProblem::Malformed)?;
        let web_url = parse_service_base(&described.web_url)?;
        let hooks_url = parse_service_base(&described.hooks_url)?;
        let issuer_public_key = IssuerPublicKey::parse_hex(described.issuer_public_key.trim())
            .map_err(|_| NessaCloudConfigProblem::IssuerKey)?;
        Ok(Self {
            web_url,
            hooks_url,
            issuer_public_key,
        })
    }

    pub fn hooks_origin(&self) -> String {
        self.hooks_url.as_str().trim_end_matches('/').to_owned()
    }
}

pub struct ConfiguredCloudEndpoint {
    config: NessaCloudConfig,
    gateway_key: GatewayPublicKey,
}

impl ConfiguredCloudEndpoint {
    pub fn new(config: NessaCloudConfig, gateway_key: GatewayPublicKey) -> Self {
        Self {
            config,
            gateway_key,
        }
    }
}

impl CloudEndpoint for ConfiguredCloudEndpoint {
    fn gateway_public_key(&self) -> GatewayPublicKey {
        self.gateway_key
    }

    fn enroll_url(
        &self,
        redirect_uri: &str,
        state: &str,
        provider: Option<SignInProvider>,
    ) -> String {
        let mut url = self
            .config
            .web_url
            .join("desktop/enroll")
            .expect("validated service base joins relative path");
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("gateway_key", &self.gateway_key.to_hex());
            pairs.append_pair("redirect_uri", redirect_uri);
            pairs.append_pair("state", state);
            if let Some(provider) = provider {
                pairs.append_pair("provider", provider.as_str());
            }
        }
        url.into()
    }
}

pub(crate) fn parse_service_base(value: &str) -> Result<Url, NessaCloudConfigProblem> {
    let mut url = Url::parse(value).map_err(|_| NessaCloudConfigProblem::Url)?;
    let loopback = match url.host() {
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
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
        return Err(NessaCloudConfigProblem::Url);
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url)
}
