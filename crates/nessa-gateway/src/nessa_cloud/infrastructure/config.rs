use nessa_protocol::nessa_cloud::defaults::{DefaultsProblem, NessaCloudDefaults};
use url::Url;

use crate::nessa_cloud::domain::IssuerPublicKey;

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
    pub pages_url: Url,
    pub service_url: Url,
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
            pages_url: defaults.pages_url,
            service_url: defaults.service_url,
            issuer_public_key: IssuerPublicKey::from_bytes(defaults.issuer_public_key),
        }
    }

    pub fn sign_in_page(&self) -> Url {
        self.web_url
            .join("device")
            .expect("a checked address joins a fixed path")
    }

    pub fn hooks_origin(&self) -> String {
        self.hooks_url.as_str().trim_end_matches('/').to_owned()
    }
}
