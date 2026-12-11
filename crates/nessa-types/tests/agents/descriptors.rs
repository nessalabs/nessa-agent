use super::*;

#[test]
fn every_name_and_provider_name_names_one_agent() {
    for agent in vendors::ids() {
        let descriptor = vendors::compiled(agent).expect("compiled");
        assert_eq!(AgentId::parse(descriptor.name), Some(agent));
        assert_eq!(
            vendors::of_session_provider(descriptor.provider_name),
            Some(agent)
        );
    }
}

#[test]
fn every_agent_can_run_under_the_default_account() {
    for agent in vendors::descriptors() {
        assert_eq!(
            agent.account_kinds.first(),
            Some(&AccountKind::Default),
            "{}",
            agent.name
        );
    }
}

#[test]
fn an_agent_with_an_account_of_its_own_names_the_home_it_points_at_that_accounts_folder() {
    for agent in vendors::descriptors() {
        let own = agent
            .account_kinds
            .iter()
            .any(|kind| *kind != AccountKind::Default);
        assert_eq!(own, agent.launch.account_home.is_some(), "{}", agent.name);
        if let Some(home) = agent.launch.account_home {
            assert!(
                agent.launch.inherited_environment.contains(&home),
                "{}: the default account inherits the home variable",
                agent.name
            );
        }
    }
}

#[test]
fn every_variable_an_agent_takes_a_sign_in_from_is_a_login_variable() {
    for agent in vendors::descriptors() {
        for variable in agent
            .credential_variables()
            .chain(agent.launch.lease_login_variables.iter().copied())
        {
            assert!(
                agent.launch.login_variables.contains(&variable),
                "{}: {variable}",
                agent.name
            );
        }
        if let Some(home) = agent.launch.account_home {
            assert!(
                !agent.launch.login_variables.contains(&home),
                "{}",
                agent.name
            );
        }
    }
}
