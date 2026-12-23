use super::{own_login, VENDORS};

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

#[test]
fn spec_program_005_own_logins_match_descriptors() {
    for agent in nessa_types::agents::vendors::ids() {
        let runs_on_one = nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch
            .api_key
            .as_ref()
            .is_some_and(|launch| launch.own_sign_in);
        assert_eq!(own_login(agent).is_some(), runs_on_one, "{}", agent.name());
    }
}
