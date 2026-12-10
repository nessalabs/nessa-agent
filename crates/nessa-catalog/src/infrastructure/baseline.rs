use super::parse_runtime_rules;
use crate::application::Catalog;
use crate::domain::{CatalogSource, RuntimeRulesError};
use nessa_types::agents::runtimes::CatalogRevision;
use serde::Deserialize;
use std::fmt;

const RUNTIMES: &str = include_str!("../../../../catalog/runtimes.json");
const REVISION: &str = include_str!("../../../../catalog/revision.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionFile {
    revision: u64,
}

#[derive(Debug)]
pub enum BaselineError {
    Revision,
    Runtimes(RuntimeRulesError),
}

impl fmt::Display for BaselineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Revision => formatter.write_str("catalog revision.json is invalid"),
            Self::Runtimes(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for BaselineError {}

pub fn baseline() -> Result<Catalog, BaselineError> {
    let revision = serde_json::from_str::<RevisionFile>(REVISION)
        .ok()
        .and_then(|file| CatalogRevision::new(file.revision))
        .ok_or(BaselineError::Revision)?;
    let runtimes = parse_runtime_rules(RUNTIMES.as_bytes()).map_err(BaselineError::Runtimes)?;
    Ok(Catalog::start(revision, CatalogSource::Baseline, runtimes))
}
