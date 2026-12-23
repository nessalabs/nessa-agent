//! Fits an uploaded image to the selected model, through `nessa-images`.
use crate::application::{ImageNormalizer, NormalizeError, NormalizeFuture, NormalizedImage};
use crate::domain::ImageModel;
use nessa_agent_domain::{
    agent_execution::prompts::ImageReference, common::value_objects::ImageMediaType,
    model_metadata::value_objects::ImageInputLimits,
};
use nessa_images::{normalize_with, Encoding, Error, Limits, LimitsError, PlatformDecoder};
use std::sync::Arc;

pub trait ModelImageLimits: Send + Sync {
    fn image_limits(&self, model: &ImageModel) -> Option<ImageInputLimits>;
}

/// The selected model's image limits, applied to every upload that says it is
/// an image.
///
/// The numbers are the model catalog's and nowhere else's. This adapter only
/// translates them: the catalog counts base64 text because providers do, the
/// library counts stored bytes; and the edge worth sending is the smaller of
/// what the model sees and what a long conversation's images are held to. A
/// message's own per-image ceiling stays absolute whatever a model allows.
///
/// The system decoder is the one thing here that reads from outside this
/// process — HEIC, AVIF and camera RAW go to the operating system — so it
/// arrives from composition rather than being reached for, and a test can put
/// a decoder that refuses, stalls, or answers nonsense in its place.
pub struct ModelImageNormalizer {
    models: Arc<dyn ModelImageLimits>,
    platform: Option<&'static dyn PlatformDecoder>,
}

impl ModelImageNormalizer {
    pub fn new(
        models: Arc<dyn ModelImageLimits>,
        platform: Option<&'static dyn PlatformDecoder>,
    ) -> Self {
        Self { models, platform }
    }

    fn limits(&self, model: &ImageModel) -> Option<Limits> {
        fitted_limits(&self.models.image_limits(model)?).ok()
    }
}

pub fn fitted_limits(model: &ImageInputLimits) -> Result<Limits, LimitsError> {
    Limits::new(
        model
            .media_types()
            .iter()
            .map(|media_type| match media_type {
                ImageMediaType::Png => Encoding::Png,
                ImageMediaType::Jpeg => Encoding::Jpeg,
                ImageMediaType::Gif => Encoding::Gif,
                ImageMediaType::Webp => Encoding::Webp,
            })
            .collect(),
        model.max_raw_bytes().min(ImageReference::MAX_BYTES),
        model.target_long_edge_px(),
    )
}

impl ImageNormalizer for ModelImageNormalizer {
    fn offers_images(&self, model: &ImageModel) -> bool {
        self.limits(model).is_some()
    }
    fn normalize<'a>(&'a self, model: &'a ImageModel, original: Vec<u8>) -> NormalizeFuture<'a> {
        Box::pin(async move {
            let limits = self.limits(model).ok_or(NormalizeError::NotOffered)?;
            let platform = self.platform;
            let fitted =
                tokio::task::spawn_blocking(move || normalize_with(&original, &limits, platform))
                    .await
                    .map_err(|_| NormalizeError::Failed)?
                    .map_err(|error| match error {
                        Error::UnsupportedEncoding | Error::Undecodable => {
                            NormalizeError::Unsupported
                        }
                        Error::TooLargeToDecode | Error::CannotFit => NormalizeError::TooLarge,
                    })?;
            Ok(NormalizedImage {
                media_type: fitted.encoding.media_type().into(),
                bytes: fitted.bytes,
            })
        })
    }
}

#[cfg(test)]
#[path = "../../tests/normalizer.rs"]
mod tests;
