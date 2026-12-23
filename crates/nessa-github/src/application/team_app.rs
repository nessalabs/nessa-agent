use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use zeroize::Zeroizing;

use crate::domain::AccessToken;

#[derive(Clone)]
pub struct AppPrivateKey(Arc<Zeroizing<String>>);

impl AppPrivateKey {
    pub fn new(pem: String) -> Option<Self> {
        (!pem.trim().is_empty()).then(|| Self(Arc::new(Zeroizing::new(pem))))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for AppPrivateKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("AppPrivateKey(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallationFacts {
    pub app_id: u64,
    pub account: String,
}

pub struct MintedToken {
    pub token: AccessToken,
    pub lifetime: Duration,
}

pub struct ConvertedApp {
    pub app_id: u64,
    pub slug: String,
    pub owner: String,
    pub key: AppPrivateKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppApiFailure {
    Unreachable,
    Unauthorized { github_now: Option<u64> },
    NotFound,
    Malformed,
}

#[async_trait]
pub trait GithubAppApi: Send + Sync {
    async fn installation(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<InstallationFacts, AppApiFailure>;
    async fn installation_token(
        &self,
        jwt: &str,
        installation: u64,
    ) -> Result<MintedToken, AppApiFailure>;
    async fn convert_manifest(&self, code: &str) -> Result<ConvertedApp, AppApiFailure>;
}
