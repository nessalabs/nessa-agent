use nessa_types::agents::{AgentId, AgentRegistry};

pub(crate) fn listing(agents: &[AgentId]) -> nessa_catalog::application::Catalog {
    nessa_catalog::infrastructure::baseline_listing(
        AgentRegistry::of_compiled(agents).expect("registry"),
    )
    .expect("catalog")
}
