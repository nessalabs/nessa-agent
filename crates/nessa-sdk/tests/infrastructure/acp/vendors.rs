use super::VENDORS;

#[test]
fn spec_agent_001_registries_match_descriptors() {
    let listed: Vec<_> = nessa_types::agents::vendors::ids()
        .map(|agent| agent.name().to_owned())
        .collect();
    let registered: Vec<_> = VENDORS
        .iter()
        .map(|vendor| vendor.descriptor.name)
        .collect();
    assert_eq!(registered, listed);
}
