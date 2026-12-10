use nessa_catalog::application::CatalogSnapshot;
use nessa_protocol::product::generated::AgentsListResult;

pub trait AgentsListing: Send + Sync {
    fn list(&self, snapshot: &CatalogSnapshot) -> Result<AgentsListResult, String>;
}

impl AgentsListing for AgentsListResult {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        serde_json::to_value(self)
            .and_then(serde_json::from_value)
            .map_err(|error| error.to_string())
    }
}
