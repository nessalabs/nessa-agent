use super::super::{
    value_objects::{EffortLevels, ImageInputLimits, ModelDescription, ModelFeatures, ModelKey},
    MetadataError,
};
use crate::common::value_objects::TokenLimits;

/// Model entity, identified by its exact provider/model key.
/// Its metadata is an immutable snapshot constructed from validated value objects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMetadata {
    key: ModelKey,
    description: ModelDescription,
    features: ModelFeatures,
    limits: TokenLimits,
    image_input: Option<ImageInputLimits>,
    effort_levels: Option<EffortLevels>,
    provider_ids: Vec<String>,
}
impl ModelMetadata {
    /// One model, from facts that go together.
    pub fn new(
        key: ModelKey,
        description: ModelDescription,
        features: ModelFeatures,
        limits: TokenLimits,
    ) -> Self {
        Self {
            key,
            description,
            features,
            limits,
            image_input: None,
            effort_levels: None,
            provider_ids: Vec::new(),
        }
    }
    /// The same model with its published image input limits. A model whose
    /// features list no image input cannot have limits for it.
    pub fn with_image_input(self, limits: ImageInputLimits) -> Result<Self, MetadataError> {
        if !self.features.input().image() {
            return Err(MetadataError::Invalid {
                field: "image input",
                reason: "limits require the image input modality",
            });
        }
        Ok(Self {
            image_input: Some(limits),
            ..self
        })
    }
    /// The same model with the reasoning effort levels its provider publishes.
    /// A model whose features say it does not reason cannot have levels.
    ///
    /// # Errors
    ///
    /// [`MetadataError::Invalid`] naming `reasoning effort` when the features
    /// do not list reasoning.
    pub fn with_effort_levels(self, levels: EffortLevels) -> Result<Self, MetadataError> {
        if !self.features.reasoning() {
            return Err(MetadataError::Invalid {
                field: "reasoning effort",
                reason: "levels require reasoning",
            });
        }
        Ok(Self {
            effort_levels: Some(levels),
            ..self
        })
    }
    /// The same model with the IDs other providers serve it under, most
    /// preferred first. Each is 1 to 128 visible ASCII characters, appears
    /// once, and differs from the model's own ID.
    ///
    /// # Errors
    ///
    /// [`MetadataError::Invalid`] naming `provider ids` for an ID that breaks
    /// one of those rules, or for more than 16 of them.
    pub fn with_provider_ids(self, ids: Vec<String>) -> Result<Self, MetadataError> {
        if ids.len() > 16 {
            return Err(MetadataError::Invalid {
                field: "provider ids",
                reason: "at most 16",
            });
        }
        for (index, id) in ids.iter().enumerate() {
            if id.is_empty() || id.len() > 128 || !id.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(MetadataError::Invalid {
                    field: "provider ids",
                    reason: "each must be 1 to 128 visible ASCII characters",
                });
            }
            if id == self.key.model_id() || ids[..index].contains(id) {
                return Err(MetadataError::Invalid {
                    field: "provider ids",
                    reason: "each must be unique and differ from the model ID",
                });
            }
        }
        Ok(Self {
            provider_ids: ids,
            ..self
        })
    }
    /// Its provider and its id there.
    pub fn key(&self) -> &ModelKey {
        &self.key
    }
    /// Its name and where it is documented.
    pub fn description(&self) -> &ModelDescription {
        &self.description
    }
    /// What it can do.
    pub fn features(&self) -> ModelFeatures {
        self.features
    }
    /// How much it takes and gives.
    pub fn limits(&self) -> TokenLimits {
        self.limits
    }
    /// Published limits for one input image. `None` for a model that takes no
    /// images, and for one whose limits are not recorded: nothing can prepare
    /// an image for that model, so it is offered none.
    pub fn image_input(&self) -> Option<&ImageInputLimits> {
        self.image_input.as_ref()
    }
    /// The reasoning effort levels the provider publishes for this model,
    /// least first, in its own names. `None` for a model that does not reason,
    /// and for one whose levels are not recorded: there is then no level to
    /// choose, and none is invented.
    pub fn effort_levels(&self) -> Option<&EffortLevels> {
        self.effort_levels.as_ref()
    }
    /// The IDs other providers serve this model under, most preferred first.
    /// Empty when none is recorded.
    pub fn provider_ids(&self) -> &[String] {
        &self.provider_ids
    }
}
