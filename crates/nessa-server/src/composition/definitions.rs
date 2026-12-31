use std::{path::Path, sync::Arc};

use nessa_definitions::application::Definitions;
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};

pub(super) fn compose(namespace: &Path) -> Option<Arc<Definitions>> {
    let Ok(policy) = CedarDefinitionPolicy::new() else {
        tracing::error!("saved agents and skills are off this run: their policy could not be read");
        return None;
    };
    match SqlDefinitions::open(&namespace.join("definitions.sqlite3")) {
        Ok(store) => Some(Definitions::new(Arc::new(store), Arc::new(policy))),
        Err(error) => {
            tracing::error!(
                ?error,
                "saved agents and skills are off this run: the store could not be opened"
            );
            None
        }
    }
}
