use super::support::*;

#[test]
fn prompt_sources_require_a_name_for_every_kind() {
    for kind in [
        PromptSourceKind::Core,
        PromptSourceKind::Plugin,
        PromptSourceKind::Mcp,
        PromptSourceKind::Skill,
        PromptSourceKind::User,
    ] {
        for name in ["", " ", "\n\t"] {
            assert_eq!(
                PromptSource::new(kind, name),
                Err(ExecutionError::EmptyValue("prompt source name"))
            );
        }
        let source = PromptSource::new(kind, " α/source ").unwrap();
        assert_eq!(source.kind(), kind);
        assert_eq!(source.name(), " α/source ");
    }
}

#[test]
fn prompt_construction_rejects_blank_completed_content() {
    let core = PromptSource::new(PromptSourceKind::Core, "system").unwrap();
    for builder in [
        SystemPromptBuilder::new(),
        SystemPromptBuilder::default()
            .text(core.clone(), " ")
            .text(core.clone(), "\n"),
    ] {
        assert_eq!(
            builder.build(),
            Err(ExecutionError::EmptyValue("prompt text"))
        );
    }
    for contributions in [vec![], vec![PromptContribution::new(core, "\t")]] {
        assert_eq!(
            SystemPrompt::new(contributions),
            Err(ExecutionError::EmptyValue("prompt text"))
        );
    }
}

#[test]
fn prompt_builder_preserves_each_contribution_and_exact_text_in_append_order() {
    let core = PromptSource::new(PromptSourceKind::Core, "system").unwrap();
    let plugin = PromptSource::new(PromptSourceKind::Plugin, "reviewer").unwrap();
    let mcp = PromptSource::new(PromptSourceKind::Mcp, "workspace").unwrap();
    let skill = PromptSource::new(PromptSourceKind::Skill, "rust").unwrap();
    let expected = vec![
        PromptContribution::new(core.clone(), "Instructions: α"),
        PromptContribution::new(plugin.clone(), "\n\n"),
        PromptContribution::new(plugin.clone(), "Review tools"),
        PromptContribution::new(mcp.clone(), "\nWorkspace: β"),
        PromptContribution::new(skill.clone(), "\nUse Rust"),
        PromptContribution::new(plugin.clone(), ""),
    ];
    let prompt = SystemPromptBuilder::new()
        .text(core.clone(), "Instructions: α")
        .text(plugin.clone(), "\n\n")
        .text(plugin.clone(), "Review tools")
        .text(mcp, "\nWorkspace: β")
        .text(skill, "\nUse Rust")
        .text(plugin, "")
        .build()
        .unwrap();
    assert_eq!(
        prompt.text().as_str(),
        "Instructions: α\n\nReview tools\nWorkspace: β\nUse Rust"
    );
    assert_eq!(
        prompt
            .contributions()
            .map(|part| (part.source(), part.text()))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|part| (part.source(), part.text()))
            .collect::<Vec<_>>()
    );
    assert_eq!(prompt.contributions().next().unwrap().source(), &core);
    assert_eq!(prompt, SystemPrompt::new(expected).unwrap());
    assert_eq!(prompt.clone(), prompt);
    let single_source = SystemPromptBuilder::new()
        .text(core.clone(), prompt.text().as_str())
        .build()
        .unwrap();
    assert_eq!(single_source.text(), prompt.text());
    assert_ne!(single_source, prompt);
    let independent = SystemPromptBuilder::new()
        .text(core, "independent")
        .build()
        .unwrap();
    assert_eq!(independent.contributions().len(), 1);
    assert_eq!(prompt.contributions().len(), 6);
}

/// A carried turn holds text that is not blank, each part within its bound;
/// one read from records is cut at a character boundary instead.
#[test]
fn a_carried_turn_holds_bounded_text_and_a_clipped_one_keeps_its_start() {
    use nessa_agent_domain::agent_execution::prompts::CarriedTurn;
    let max = CarriedTurn::MAX_PART_BYTES;
    assert_eq!(
        CarriedTurn::new(None, Some(" \n"), None),
        Err(ExecutionError::EmptyValue("carried turn"))
    );
    for (said, reply, field) in [
        (Some("x".repeat(max + 1)), None, "carried turn text"),
        (None, Some("x".repeat(max + 1)), "carried turn reply"),
    ] {
        assert_eq!(
            CarriedTurn::new(said.as_deref(), reply.as_deref(), None),
            Err(ExecutionError::ValueTooLong {
                field,
                max_bytes: max
            })
        );
    }
    let turn = CarriedTurn::new(Some("said"), Some("x".repeat(max).as_str()), None).unwrap();
    assert_eq!(turn.said(), Some("said"));
    assert_eq!(turn.text_bytes(), 4 + max);
    let only = CarriedTurn::new(Some(" "), Some("reply"), None).unwrap();
    assert_eq!((only.said(), only.reply()), (None, Some("reply")));

    let long = format!("a{}", "é".repeat(max));
    let clipped = CarriedTurn::clipped(Some(&long), Some(" short "), None).unwrap();
    assert_eq!(clipped.said().unwrap().len(), max - 1);
    assert!(long.starts_with(clipped.said().unwrap()));
    assert_eq!(clipped.reply(), Some("short"));
    assert_eq!(CarriedTurn::clipped(Some(" "), None, None), None);
    assert_eq!(CarriedTurn::clipped(None, None, None), None);
}

/// History keeps the newest turns within both bounds and counts the rest;
/// one read back past either bound is refused.
#[test]
fn carried_history_keeps_the_newest_within_its_bounds_and_refuses_more() {
    use nessa_agent_domain::agent_execution::prompts::{CarriedHistory, CarriedTurn};
    let empty = CarriedHistory::newest(0, Vec::new());
    assert!(empty.is_empty());
    assert_eq!(empty.text_bytes(), 0);
    assert!(!CarriedHistory::newest(1, Vec::new()).is_empty());

    let big =
        || CarriedTurn::new(Some(&"x".repeat(CarriedTurn::MAX_PART_BYTES)), None, None).unwrap();
    let fits = CarriedHistory::MAX_TEXT_BYTES / CarriedTurn::MAX_PART_BYTES;
    let history = CarriedHistory::newest(u32::MAX, (0..fits + 3).map(|_| big()).collect());
    assert_eq!(history.turns().len(), fits);
    assert_eq!(history.omitted(), u32::MAX);
    assert_eq!(history.text_bytes(), CarriedHistory::MAX_TEXT_BYTES);
    assert!(!history.is_empty());

    let small = || CarriedTurn::new(Some("t"), None, None).unwrap();
    assert_eq!(
        CarriedHistory::new(
            (0..=CarriedHistory::MAX_TURNS).map(|_| small()).collect(),
            0
        ),
        Err(ExecutionError::TooManyValues {
            field: "carried history turns",
            max: CarriedHistory::MAX_TURNS
        })
    );
    assert_eq!(
        CarriedHistory::new((0..=fits).map(|_| big()).collect(), 0),
        Err(ExecutionError::ValueTooLong {
            field: "carried history",
            max_bytes: CarriedHistory::MAX_TEXT_BYTES
        })
    );
    let read = CarriedHistory::new(vec![small()], 7).unwrap();
    assert_eq!((read.turns().len(), read.omitted()), (1, 7));
}

#[test]
fn carried_turns_retain_agent_origin_and_account_for_its_identity() {
    use nessa_agent_domain::agent_execution::executions::{AgentSource, ExecutionId};
    use nessa_types::app_identity::ExtensionAppId;
    let source = AgentSource::new(
        "8b547a4b-6974-49a4-b878-d13a9c031f16",
        ExecutionId::new("source").unwrap(),
    )
    .unwrap();
    let agent = CarriedTurn::new(Some("said"), Some("reply"), Some(source.clone())).unwrap();
    assert_eq!(agent.agent_source(), Some(&source));
    assert_eq!(
        agent.payload_bytes(),
        agent.text_bytes() + source.payload_bytes()
    );
    let clipped = CarriedTurn::clipped(
        Some(&"é".repeat(CarriedTurn::MAX_PART_BYTES)),
        None,
        Some(source.clone()),
    )
    .unwrap();
    assert_eq!(clipped.agent_source(), Some(&source));
    let person = CarriedTurn::new(Some("person"), None, None).unwrap();
    assert_eq!(person.agent_source(), None);
    assert_eq!(person.payload_bytes(), person.text_bytes());
    let plugin = ExtensionAppId::new("notes").unwrap();
    let by_plugin = agent.clone().by_plugin(Some(plugin.clone()));
    assert_eq!(by_plugin.agent_source(), None);
    assert_eq!(by_plugin.plugin(), Some(&plugin));
    assert_eq!(
        by_plugin.payload_bytes(),
        by_plugin.text_bytes() + plugin.as_str().len()
    );
    let history = CarriedHistory::new(vec![person, agent], 0).unwrap();
    assert_eq!(
        history.payload_bytes(),
        history.text_bytes() + source.payload_bytes()
    );
    assert_eq!(CarriedHistory::newest(0, history.turns().to_vec()), history);
}

#[test]
fn spec_appchats_005_a_carried_turn_names_its_plugin_and_counts_that_name() {
    let plugin = nessa_types::app_identity::ExtensionAppId::new("notes").unwrap();
    let turn = CarriedTurn::new(Some("Sum up"), Some("Done"), None).unwrap();
    assert_eq!(turn.payload_bytes(), "Sum upDone".len());
    assert_eq!(turn.clone().by_plugin(None), turn);
    let by_plugin = turn.by_plugin(Some(plugin.clone()));
    assert_eq!(by_plugin.plugin(), Some(&plugin));
    assert_eq!(by_plugin.agent_source(), None);
    assert_eq!(by_plugin.payload_bytes(), "Sum upDonenotes".len());
}

#[test]
fn a_turn_offer_is_one_line_within_its_bound() {
    let longest = "a".repeat(TurnOffer::MAX_BYTES);
    assert_eq!(TurnOffer::new(&longest).unwrap().text(), longest);
    assert_eq!(
        TurnOffer::new("point\non\tthe screen").unwrap().text(),
        "point on the screen"
    );
    assert_eq!(
        TurnOffer::new(" \n"),
        Err(ExecutionError::EmptyValue("turn offer"))
    );
    assert_eq!(
        TurnOffer::new(&format!("{longest}a")),
        Err(ExecutionError::ValueTooLong {
            field: "turn offer",
            max_bytes: TurnOffer::MAX_BYTES,
        })
    );
}
