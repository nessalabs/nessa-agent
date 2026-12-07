use super::VENDORS;

#[test]
fn spec_agent_001_registries_match_descriptors() {
    let listed: Vec<_> = nessa_types::agents::all()
        .iter()
        .map(|agent| agent.name)
        .collect();
    let registered: Vec<_> = VENDORS
        .iter()
        .map(|vendor| vendor.descriptor.name)
        .collect();
    assert_eq!(registered, listed);
}
