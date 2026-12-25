//! JSON boundary. The host opens its chosen file and passes a reader at startup.

use crate::{
    dto::ModelMetadataDto,
    model_catalog::{CatalogError, ModelCatalog},
};
use nessa_types::agents::AgentRegistry;
use serde::Deserialize;
use std::sync::Arc;
use std::{error::Error, fmt, io::Read};

/// A catalog file.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogDocument {
    /// The day the entries were last checked.
    pub verified_on: String,
    /// Every model in it.
    pub models: Vec<ModelMetadataDto>,
}

impl CatalogDocument {
    /// Read a catalog file.
    pub fn parse(bytes: &[u8]) -> Result<Self, LoadCatalogError> {
        serde_json::from_slice(bytes).map_err(LoadCatalogError::Json)
    }

    /// The catalog it describes, for `agents`.
    pub fn catalog(self, agents: Arc<AgentRegistry>) -> Result<ModelCatalog, LoadCatalogError> {
        ModelCatalog::from_metadata(self.verified_on, self.models, agents)
            .map_err(LoadCatalogError::Invalid)
    }
}

/// Why a catalog file cannot be used.
#[derive(Debug)]
pub enum LoadCatalogError {
    /// It is not JSON of the expected shape.
    Json(serde_json::Error),
    /// What it says is refused.
    Invalid(CatalogError),
}

impl fmt::Display for LoadCatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "cannot read model metadata JSON: {error}"),
            Self::Invalid(error) => error.fmt(f),
        }
    }
}

impl Error for LoadCatalogError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(match self {
            Self::Json(error) => error,
            Self::Invalid(error) => error,
        })
    }
}

/// Read a catalog file and check it.
pub fn load_catalog(
    reader: impl Read,
    agents: Arc<AgentRegistry>,
) -> Result<ModelCatalog, LoadCatalogError> {
    let document: CatalogDocument =
        serde_json::from_reader(reader).map_err(LoadCatalogError::Json)?;
    document.catalog(agents)
}
