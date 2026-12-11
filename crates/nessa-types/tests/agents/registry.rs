use super::*;

fn named(name: &str) -> AgentId {
    AgentId::parse(name).expect(name)
}

#[test]
fn spec_agent_030_the_compiled_registry_lists_every_compiled_agent_in_order() {
    let registry = AgentRegistry::compiled();
    let listed: Vec<AgentId> = registry.ids().collect();
    let compiled: Vec<AgentId> = vendors::ids().collect();
    assert_eq!(listed, compiled);
    assert!(registry
        .listed()
        .all(|entry| entry.kind() == AgentKind::Compiled));
    assert!(listed.len() <= AgentRegistry::MAX_AGENTS);
}

#[test]
fn spec_agent_031_a_registry_lists_only_what_it_was_built_with() {
    let registry =
        AgentRegistry::of_compiled(&[AgentId::CODEX, AgentId::CLAUDE]).expect("registry");
    let listed: Vec<AgentId> = registry.ids().collect();
    assert_eq!(listed, [AgentId::CLAUDE, AgentId::CODEX]);
    assert!(registry.get(AgentId::OPENCODE).is_none());
    assert!(registry.get(named("retired-agent")).is_none());
    assert_eq!(
        registry.get(AgentId::CODEX).map(RegistryEntry::descriptor),
        vendors::compiled(AgentId::CODEX)
    );
}

#[test]
fn spec_agent_031_a_registry_refuses_duplicates_unknown_agents_and_too_many() {
    assert_eq!(
        AgentRegistry::of_compiled(&[AgentId::CLAUDE, AgentId::CLAUDE]),
        Err(RegistryError::Duplicate(AgentId::CLAUDE))
    );
    assert_eq!(
        AgentRegistry::of_compiled(&[named("retired-agent")]),
        Err(RegistryError::Unknown(named("retired-agent")))
    );
    let many = vec![AgentId::CLAUDE; AgentRegistry::MAX_AGENTS + 1];
    assert_eq!(
        AgentRegistry::of_compiled(&many),
        Err(RegistryError::TooMany)
    );
}

#[test]
fn spec_agent_030_lookups_answer_only_for_listed_agents() {
    let all = AgentRegistry::compiled();
    let some = AgentRegistry::of_compiled(&[AgentId::CLAUDE]).expect("registry");
    for entry in all.listed() {
        let descriptor = entry.descriptor();
        assert_eq!(
            all.of_catalog_provider(descriptor.catalog_provider)
                .map(RegistryEntry::id),
            Some(entry.id())
        );
        assert_eq!(
            all.of_session_provider(descriptor.provider_name)
                .map(RegistryEntry::id),
            Some(entry.id())
        );
        assert_eq!(
            all.of_catalog_name(entry.id().name())
                .map(RegistryEntry::id),
            Some(entry.id())
        );
        let listed_in_some = entry.id() == AgentId::CLAUDE;
        assert_eq!(
            some.of_catalog_provider(descriptor.catalog_provider)
                .is_some(),
            listed_in_some
        );
        assert_eq!(
            some.of_session_provider(descriptor.provider_name).is_some(),
            listed_in_some
        );
    }
}

#[test]
fn a_kind_names_itself_on_the_wire() {
    assert_eq!(AgentKind::Compiled.as_str(), "compiled");
    assert_eq!(AgentKind::StandardAcp.as_str(), "standard-acp");
}
