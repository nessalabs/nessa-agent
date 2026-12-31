use super::*;
use crate::testing::{kept_skill, save, EVERYONE};
use nessa_definitions::domain::{Kind, AGENT_FILE};

fn dana() -> (OrganizationId, PrincipalId) {
    let (organization, person) = EVERYONE;
    (
        OrganizationId::new(organization).unwrap(),
        PrincipalId::new(person).unwrap(),
    )
}

fn named(name: &str) -> AskedVersion {
    AskedVersion {
        name: name.into(),
        version: None,
    }
}

#[tokio::test]
async fn spec_defs_012_a_chat_is_told_the_versions_it_was_given() {
    let (_folder, definitions) = kept_skill().await;
    let agent = "---\nname: reviewer\ndescription: Reviews\nagent: claude\nmodel: some-model\n\
                 effort: high\nskills:\n  - review\n---\n\nLook twice.\n";
    save(&definitions, Kind::Agent, "reviewer", AGENT_FILE, agent).await;
    let starts = over(definitions.clone());
    let (organization, person) = dana();
    let wanted = AskedStart {
        agent: Some(named("reviewer")),
        skills: Vec::new(),
    };
    let chosen = starts.choose(&organization, &person, &wanted).await;
    let chosen = chosen.unwrap();
    assert_eq!(chosen.agent, AgentId::parse("claude"));
    assert_eq!(chosen.model.as_deref(), Some("some-model"));
    assert_eq!(chosen.effort, EffortLevel::new("high".into()).ok());
    let review = ExactVersion {
        name: "review".into(),
        version: 1,
    };
    assert_eq!(chosen.start.skills, [review]);
    let told = starts.told(&chosen.start).await.unwrap();
    assert!(told.starts_with("Look twice."), "{told}");
    assert!(told.contains("- review: "), "{told}");
}

#[tokio::test]
async fn spec_defs_013_a_name_that_is_not_there_is_not_found() {
    let (_folder, definitions) = kept_skill().await;
    let starts = over(definitions);
    let (organization, person) = dana();
    for name in ["nothing", "Not A Name"] {
        let wanted = AskedStart {
            agent: None,
            skills: vec![named(name)],
        };
        let refused = starts.choose(&organization, &person, &wanted).await;
        assert_eq!(refused, Err(SavedStartProblem::NotFound), "{name}");
    }
    let gone = SavedStart {
        organization: EVERYONE.0.into(),
        person: EVERYONE.1.into(),
        agent: None,
        skills: vec![ExactVersion {
            name: "review".into(),
            version: 9,
        }],
    };
    let told = starts.told(&gone).await;
    assert_eq!(told, Err(SavedStartProblem::Unavailable));
}
