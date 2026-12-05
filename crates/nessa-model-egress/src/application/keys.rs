use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use zeroize::Zeroizing;

use super::store::EgressStoreError;

pub struct ProviderKey(Zeroizing<String>);

impl ProviderKey {
    pub fn new(key: String) -> Self {
        Self(Zeroizing::new(key))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ProviderKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProviderKey(..)")
    }
}

#[async_trait]
pub trait ModelKeyWriter: Send + Sync + 'static {
    async fn set(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
        key: &ProviderKey,
    ) -> Result<Option<ProviderKey>, EgressStoreError>;
    async fn clear(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError>;
}

#[async_trait]
pub trait ModelKeys: Send + Sync + 'static {
    async fn key(
        &self,
        org: &str,
        group: &str,
        provider: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError>;
}
