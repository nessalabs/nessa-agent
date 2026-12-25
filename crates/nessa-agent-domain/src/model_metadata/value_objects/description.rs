use super::super::{error::invalid, MetadataError};
use crate::common::value_objects::{Date, Url};

/// What a model is called and where to read about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelDescription {
    display_name: String,
    knowledge_cutoff: Option<Date>,
    documentation_url: Url,
}
impl ModelDescription {
    /// Validate a nonblank label and HTTPS documentation URL. A runtime
    /// choice may omit the cutoff when the adapter does not report one.
    ///
    /// # Errors
    /// Returns a metadata error for a blank name or insecure URL.
    pub fn new(
        display_name: String,
        knowledge_cutoff: impl Into<Option<Date>>,
        documentation_url: Url,
    ) -> Result<Self, MetadataError> {
        if display_name.trim().is_empty() {
            return Err(invalid("display name", "must not be blank"));
        }
        if documentation_url.scheme() != "https" {
            return Err(invalid("documentation URL", "requires HTTPS"));
        }
        Ok(Self {
            display_name,
            knowledge_cutoff: knowledge_cutoff.into(),
            documentation_url,
        })
    }
    /// Its name for people.
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    /// The published cutoff, if the source supplied one.
    pub fn knowledge_cutoff(&self) -> Option<&Date> {
        self.knowledge_cutoff.as_ref()
    }
    /// Its page at its provider.
    pub fn documentation_url(&self) -> &Url {
        &self.documentation_url
    }
}
