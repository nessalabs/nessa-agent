use super::*;

#[test]
fn every_name_and_provider_name_names_one_agent() {
    for agent in all() {
        assert_eq!(named(agent.name), Some(*agent));
        assert_eq!(of_provider(agent.provider_name), Some(*agent));
    }
}

#[test]
fn every_agent_can_run_under_the_default_account() {
    for agent in all() {
        assert_eq!(
            agent.account_kinds.first(),
            Some(&AccountKind::Default),
            "{}",
            agent.name
        );
    }
}
