use nessa_protocol::nessa_cloud::defaults::{DefaultsProblem, NessaCloudDefaults};
use url::Url;

use crate::nessa_cloud::application::CloudEndpoint;
use crate::nessa_cloud::domain::{GatewayPublicKey, IssuerPublicKey, SignInProvider};

pub use nessa_protocol::nessa_cloud::defaults::parse_service_base;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NessaCloudConfigProblem {
    Malformed,
    Url,
    IssuerKey,
}

impl From<DefaultsProblem> for NessaCloudConfigProblem {
    fn from(problem: DefaultsProblem) -> Self {
        match problem {
            DefaultsProblem::Malformed => Self::Malformed,
            DefaultsProblem::Url => Self::Url,
            DefaultsProblem::IssuerKey => Self::IssuerKey,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NessaCloudConfig {
    pub web_url: Url,
    pub hooks_url: Url,
    pub devices_url: Url,
    pub pages_url: Url,
    pub issuer_public_key: IssuerPublicKey,
}

impl NessaCloudConfig {
    pub fn released() -> Self {
        Self::from_defaults(NessaCloudDefaults::released())
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, NessaCloudConfigProblem> {
        Ok(Self::from_defaults(NessaCloudDefaults::parse(bytes)?))
    }

    fn from_defaults(defaults: NessaCloudDefaults) -> Self {
        Self {
            web_url: defaults.web_url,
            hooks_url: defaults.hooks_url,
            devices_url: defaults.devices_url,
            pages_url: defaults.pages_url,
            issuer_public_key: IssuerPublicKey::from_bytes(defaults.issuer_public_key),
        }
    }

    pub fn hooks_origin(&self) -> String {
        self.hooks_url.as_str().trim_end_matches('/').to_owned()
    }

    pub fn devices_origin(&self) -> String {
        self.devices_url.as_str().trim_end_matches('/').to_owned()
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
        sealing: &str,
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
            pairs.append_pair("device", &self.gateway_key.device_id());
            pairs.append_pair("redirect_uri", redirect_uri);
            pairs.append_pair("state", state);
            pairs.append_pair("sealing", sealing);
            if let Some(provider) = provider {
                pairs.append_pair("provider", provider.as_str());
            }
        }
        url.into()
    }
}
