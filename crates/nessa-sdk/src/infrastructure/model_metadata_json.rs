//! JSON boundary. The host opens its chosen file and passes a reader at startup.

use crate::application::{
    dto::ModelMetadataDto,
    model_catalog::{CatalogError, ModelCatalog},
};
use nessa_types::agents::AgentRegistry;
use serde::Deserialize;
use std::sync::Arc;
use std::{error::Error, fmt, io::Read};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogDocument {
    pub verified_on: String,
    pub models: Vec<ModelMetadataDto>,
}

impl CatalogDocument {
    pub fn parse(bytes: &[u8]) -> Result<Self, LoadCatalogError> {
        serde_json::from_slice(bytes).map_err(LoadCatalogError::Json)
    }

    pub fn catalog(self, agents: Arc<AgentRegistry>) -> Result<ModelCatalog, LoadCatalogError> {
        ModelCatalog::from_metadata(self.verified_on, self.models, agents)
            .map_err(LoadCatalogError::Invalid)
    }
}

#[derive(Debug)]
pub enum LoadCatalogError {
    Json(serde_json::Error),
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

pub fn load_catalog(
    reader: impl Read,
    agents: Arc<AgentRegistry>,
) -> Result<ModelCatalog, LoadCatalogError> {
    let document: CatalogDocument =
        serde_json::from_reader(reader).map_err(LoadCatalogError::Json)?;
    document.catalog(agents)
}
