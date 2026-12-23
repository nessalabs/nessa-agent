use std::time::Duration;

use async_trait::async_trait;

use crate::github::domain::AccessToken;
use nessa_github::application::{AppPrivateKey, InstallationFacts};

pub const TOKEN_MARGIN: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug)]
pub struct GithubAppRegistration {
    pub app_id: u64,
    pub slug: String,
    pub owner: String,
    pub key: AppPrivateKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryFailure {
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registered {
    Created,
    AlreadyRegistered,
}

#[async_trait]
pub trait GithubAppRegistry: Send + Sync {
    async fn read(&self) -> Result<Option<GithubAppRegistration>, RegistryFailure>;
    async fn create(
        &self,
        registration: &GithubAppRegistration,
    ) -> Result<Registered, RegistryFailure>;
}

#[derive(Clone)]
pub struct IssuedInstallationToken {
    pub token: AccessToken,
    pub expires_at_ms: u64,
}

impl IssuedInstallationToken {
    pub fn usable_at(&self, wall_ms: u64) -> bool {
        u64::try_from(TOKEN_MARGIN.as_millis())
            .ok()
            .and_then(|margin| wall_ms.checked_add(margin))
            .is_some_and(|needed| self.expires_at_ms >= needed)
    }
}

pub fn wall_ms() -> Option<u64> {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallationFailure {
    NotRegistered,
    UnknownInstallation,
    Unavailable,
}

#[async_trait]
pub trait GithubInstallationTokens: Send + Sync {
    async fn token(
        &self,
        installation: u64,
    ) -> Result<IssuedInstallationToken, InstallationFailure>;
    async fn installation(
        &self,
        installation: u64,
    ) -> Result<InstallationFacts, InstallationFailure>;
    fn forget(&self, installation: u64);
}
