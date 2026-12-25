use super::super::entities::ModelMetadata;
use super::super::value_objects::ModelKey;
use super::super::{error::invalid, MetadataError};
use crate::common::value_objects::Date;
use std::collections::HashSet;

/// Catalog aggregate: construction protects unique identities across its model entities.
/// It owns no persistence, mutable lifecycle, or domain event machinery.
#[derive(Clone, Debug)]
pub struct Catalog {
    verified_on: Date,
    models: Vec<ModelMetadata>,
}
impl Catalog {
    /// A catalog of `models` as they were on `verified_on`.
    pub fn new(verified_on: Date, models: Vec<ModelMetadata>) -> Result<Self, MetadataError> {
        if !verified_on.is_day() {
            return Err(invalid("verification date", "requires day precision"));
        }
        if models.is_empty() {
            return Err(MetadataError::EmptyCatalog);
        }
        let mut keys = HashSet::new();
        for model in &models {
            if !keys.insert(model.key()) {
                return Err(MetadataError::Duplicate(model.key().clone()));
            }
        }
        let mut served = HashSet::new();
        for model in &models {
            for id in model.provider_ids() {
                let taken = models.iter().any(|other| {
                    other.key().provider() == model.key().provider() && other.key().model_id() == id
                });
                if taken || !served.insert((model.key().provider(), id)) {
                    return Err(invalid(
                        "provider ids",
                        "each names one model and no model's own ID",
                    ));
                }
            }
        }
        Ok(Self {
            verified_on,
            models,
        })
    }
    /// The day the entries were last checked.
    pub fn verified_on(&self) -> &Date {
        &self.verified_on
    }
    /// Every model, in the order it was given.
    pub fn models(&self) -> &[ModelMetadata] {
        &self.models
    }
    /// The model with this key.
    pub fn find(&self, key: &ModelKey) -> Option<&ModelMetadata> {
        self.models.iter().find(|model| model.key() == key)
    }
}
