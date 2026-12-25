use crate::common::value_objects::TokenLimits;
use crate::model_metadata::{
    entities::ModelMetadata,
    value_objects::{EffortLevels, ImageInputLimits, Modalities, ModelFeatures, ModelKey},
};
use std::{error::Error, fmt};

/// Binding declarations are ceilings, never overrides of model facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindingRestrictions {
    features: ModelFeatures,
    limits: TokenLimits,
}
impl BindingRestrictions {
    /// What a model can do, and how much of it.
    pub fn new(features: ModelFeatures, limits: TokenLimits) -> Self {
        Self { features, limits }
    }
}

/// A kind of content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modality {
    /// Written words.
    Text,
    /// Pictures.
    Image,
    /// Sound.
    Audio,
}

/// A feature a command needs from the execution it is sent to, checked by
/// [`EffectiveCapabilities::supports`] and [`EffectiveCapabilities::validate`]
/// against the snapshot, never against the catalogue alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityRequirement {
    /// Content of this modality is sent to the model.
    Input(Modality),
    /// Content of this modality is expected back.
    Output(Modality),
    /// The model may call tools.
    ToolUse,
    /// The model reasons. Supported only where both the model and the binding
    /// do; the binding then offers the model's published effort levels
    /// ([`EffectiveCapabilities::effort_levels`]).
    Reasoning,
    /// Fast mode is on: faster output, not a reasoning level. Supported only
    /// where the model publishes it and the binding can turn it on. No binding
    /// can today, so it is unsupported everywhere for now.
    FastMode,
}

/// Why a request does not fit a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityError {
    /// A limit was set higher than the model's own.
    ConfiguredLimitExceeded {
        /// Which limit.
        limit: &'static str,
        /// What it was set to.
        configured: u32,
        /// The model's own.
        maximum: u32,
    },
    /// The model and the way it is reached share no kind of input.
    NoInputModality,
    /// The model and the way it is reached share no kind of output.
    NoOutputModality,
    /// The model cannot do this.
    Unsupported(CapabilityRequirement),
    /// The answer was given no room, or more than the model allows.
    InvalidOutputBudget {
        /// The room that was asked for.
        requested: u32,
        /// The most there is.
        maximum: u32,
    },
    /// The input and the room for the answer are more than the model holds.
    ContextWindowExceeded {
        /// What the input takes.
        input_tokens: u64,
        /// The room kept for the answer.
        output_tokens: u32,
        /// What the model holds.
        maximum: u32,
    },
}
impl fmt::Display for CapabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfiguredLimitExceeded { limit, configured, maximum } => write!(f, "configured {limit} {configured} exceeds execution ceiling {maximum}"),
            Self::NoInputModality => write!(f, "model and binding share no input modality"),
            Self::NoOutputModality => write!(f, "model and binding share no output modality"),
            Self::Unsupported(requirement) => write!(f, "unsupported capability: {requirement:?}"),
            Self::InvalidOutputBudget { requested, maximum } => write!(f, "output budget {requested} must be positive and at most {maximum}"),
            Self::ContextWindowExceeded { input_tokens, output_tokens, maximum } => write!(f, "input tokens {input_tokens} plus output budget {output_tokens} exceed context window {maximum}"),
        }
    }
}
impl Error for CapabilityError {}

/// An owned snapshot for one model and execution configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveCapabilities {
    model: ModelKey,
    features: ModelFeatures,
    limits: TokenLimits,
    image_input: Option<ImageInputLimits>,
    effort_levels: Option<EffortLevels>,
}
impl EffectiveCapabilities {
    /// Binding and model ceilings intersect; explicit configuration must fit.
    pub fn new(
        model: &ModelMetadata,
        binding: BindingRestrictions,
        configured_limits: TokenLimits,
    ) -> Result<Self, CapabilityError> {
        let published = model.features();
        // Images are offered only when the model's image limits are recorded:
        // without them nothing can prepare an image the model will accept.
        let image_input = (published.input().image() && binding.features.input().image())
            .then(|| model.image_input().cloned())
            .flatten();
        let input = intersect(published.input(), binding.features.input())
            .and_then(|shared| {
                Modalities::new(
                    shared.text(),
                    shared.image() && image_input.is_some(),
                    shared.audio(),
                )
                .ok()
            })
            .ok_or(CapabilityError::NoInputModality)?;
        let output = intersect(published.output(), binding.features.output())
            .ok_or(CapabilityError::NoOutputModality)?;
        for (limit, configured, maximum) in [
            (
                "context window",
                configured_limits.max_context_window(),
                model
                    .limits()
                    .max_context_window()
                    .min(binding.limits.max_context_window()),
            ),
            (
                "output",
                configured_limits.max_output(),
                model.limits().max_output().min(binding.limits.max_output()),
            ),
        ] {
            if configured > maximum {
                return Err(CapabilityError::ConfiguredLimitExceeded {
                    limit,
                    configured,
                    maximum,
                });
            }
        }
        let reasoning = published.reasoning() && binding.features.reasoning();
        // The levels go with reasoning: a binding that cannot run the model's
        // reasoning selection offers none of its levels.
        let effort_levels = reasoning.then(|| model.effort_levels().cloned()).flatten();
        Ok(Self {
            model: model.key().clone(),
            features: ModelFeatures::new(
                input,
                output,
                published.tool_use() && binding.features.tool_use(),
                reasoning,
                published.fast_mode() && binding.features.fast_mode(),
            ),
            limits: configured_limits,
            image_input,
            effort_levels,
        })
    }
    /// The model these are for.
    pub fn model(&self) -> &ModelKey {
        &self.model
    }
    /// What it can do.
    pub fn features(&self) -> ModelFeatures {
        self.features
    }
    /// How much it takes and gives.
    pub fn limits(&self) -> TokenLimits {
        self.limits
    }
    /// The model's image limits, present exactly when image input is offered.
    pub fn image_input(&self) -> Option<&ImageInputLimits> {
        self.image_input.as_ref()
    }
    /// The model's published effort levels, present exactly when reasoning is
    /// offered and the model records its levels. Never more than the model
    /// publishes; a harness's own narrower list is not read here.
    pub fn effort_levels(&self) -> Option<&EffortLevels> {
        self.effort_levels.as_ref()
    }
    /// Whether it can do `requirement`.
    pub fn supports(&self, requirement: CapabilityRequirement) -> bool {
        match requirement {
            CapabilityRequirement::Input(modality) => supports(self.features.input(), modality),
            CapabilityRequirement::Output(modality) => supports(self.features.output(), modality),
            CapabilityRequirement::ToolUse => self.features.tool_use(),
            CapabilityRequirement::Reasoning => self.features.reasoning(),
            CapabilityRequirement::FastMode => self.features.fast_mode(),
        }
    }
    /// Validate requirements and a token budget before accepting input.
    /// The caller supplies the total context input count (including history/tools)
    /// and reserves output, including reasoning where applicable. This does not
    /// tokenize content or infer provider-specific accounting.
    pub fn validate(
        &self,
        requirements: &[CapabilityRequirement],
        input_tokens: u64,
        output_tokens: u32,
    ) -> Result<(), CapabilityError> {
        for requirement in requirements {
            if !self.supports(*requirement) {
                return Err(CapabilityError::Unsupported(*requirement));
            }
        }
        if output_tokens == 0 || output_tokens > self.limits.max_output() {
            return Err(CapabilityError::InvalidOutputBudget {
                requested: output_tokens,
                maximum: self.limits.max_output(),
            });
        }
        if u128::from(input_tokens) + u128::from(output_tokens)
            > u128::from(self.limits.max_context_window())
        {
            return Err(CapabilityError::ContextWindowExceeded {
                input_tokens,
                output_tokens,
                maximum: self.limits.max_context_window(),
            });
        }
        Ok(())
    }
}
fn intersect(a: Modalities, b: Modalities) -> Option<Modalities> {
    Modalities::new(
        a.text() && b.text(),
        a.image() && b.image(),
        a.audio() && b.audio(),
    )
    .ok()
}
fn supports(modalities: Modalities, modality: Modality) -> bool {
    match modality {
        Modality::Text => modalities.text(),
        Modality::Image => modalities.image(),
        Modality::Audio => modalities.audio(),
    }
}
