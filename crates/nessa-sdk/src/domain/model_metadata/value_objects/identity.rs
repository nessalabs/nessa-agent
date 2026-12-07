use super::super::{error::invalid, MetadataError};

/// Identity is the pair, not a model ID alone. No alias normalization.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ModelKey {
    provider: ModelProvider,
    model_id: String,
}
impl ModelKey {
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
    pub fn provider(&self) -> ModelProvider {
        self.provider
    }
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
    pub fn as_str(self) -> &'static str {
        self.0
    }
}
impl TryFrom<&str> for ModelProvider {
    type Error = MetadataError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        nessa_types::agents::all()
            .iter()
            .find(|agent| {
                agent.catalog_provider == value
                    || nessa_types::agents::vendors::named_back(agent.catalog_provider) == value
            })
            .map(|agent| Self::of(agent))
            .ok_or_else(|| MetadataError::UnsupportedProvider(value.into()))
    }
}
