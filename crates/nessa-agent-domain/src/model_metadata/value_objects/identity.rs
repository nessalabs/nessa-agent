use super::super::{error::invalid, MetadataError};

/// Identity is the pair, not a model ID alone. No alias normalization.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ModelKey {
    provider: ModelProvider,
    model_id: String,
}
impl ModelKey {
    /// The model `model_id` of `provider`.
    pub fn new(provider: ModelProvider, model_id: String) -> Result<Self, MetadataError> {
        if model_id.is_empty()
            || model_id
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(invalid(
                "model ID",
                "must be a nonempty identifier without whitespace or control characters",
            ));
        }
        Ok(Self { provider, model_id })
    }
    /// Who offers it.
    pub fn provider(&self) -> ModelProvider {
        self.provider
    }
    /// Its id there.
    pub fn model_id(&self) -> &str {
        &self.model_id
    }
}

/// Who serves a model: a provider name some agent's descriptor files its
/// catalog models under (`catalog_provider`), and no other.
///
/// A provider here is who serves the model, which is not the same question as
/// which harness is driving it: one harness can reach several providers'
/// models, and a gateway of an agent's own is a provider whose model names
/// mean something only within it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModelProvider(&'static str);
impl ModelProvider {
    /// The provider that serves `agent`'s catalog models.
    pub fn of(agent: &'static nessa_types::agents::AgentDescriptor) -> Self {
        Self(agent.catalog_provider)
    }
    /// Its name in settings and in the catalog.
    pub fn as_str(self) -> &'static str {
        self.0
    }
}
impl ModelProvider {
    /// The provider `value` names, when an agent `agents` lists serves it.
    pub fn listed(
        agents: &nessa_types::agents::AgentRegistry,
        value: &str,
    ) -> Result<Self, MetadataError> {
        agents
            .of_catalog_provider(value)
            .map(|entry| Self::of(entry.descriptor()))
            .ok_or_else(|| MetadataError::UnsupportedProvider(value.into()))
    }
}
