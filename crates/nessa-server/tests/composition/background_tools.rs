use super::*;
use crate::conversation::domain::SetupTrouble;

#[test]
fn background_matches_both_current_provider_inputs_and_rejects_contradictions() {
    let task = BackgroundTaskId::new("task-1").unwrap();
    let command = BackgroundCommand::new("printf result", 120).unwrap();
    let arguments = json!({"taskId":"task-1","command":"printf result"});
    let envelope = |arguments: Value| json!({"server":BACKGROUND_SERVER,"tool":BACKGROUND_START,"arguments":arguments});
    for valid in [
        arguments.clone(),
        envelope(arguments.clone()),
        envelope(json!({
            "taskId":"task-1","command":"printf result","timeoutSeconds":120
        })),
    ] {
        assert!(
            Arguments.matches(&valid.to_string(), &task, &command),
            "{valid}"
        );
    }
    for invalid in [
        json!({"server":"other","tool":BACKGROUND_START,"arguments":arguments}),
        json!({"server":BACKGROUND_SERVER,"tool":"cancel","arguments":arguments}),
        json!({"server":BACKGROUND_SERVER,"tool":BACKGROUND_START,"arguments":arguments,"extra":true}),
        envelope(json!({"taskId":"other","command":"printf result"})),
        envelope(json!({"taskId":"task-1","command":"other"})),
        envelope(json!({"taskId":"task-1","command":"printf result","timeoutSeconds":1})),
        envelope(json!({"taskId":"task-1","command":"printf result","extra":true})),
        envelope(Value::Null),
        envelope(envelope(arguments)),
    ] {
        assert!(
            !Arguments.matches(&invalid.to_string(), &task, &command),
            "{invalid}"
        );
    }
    for duplicate in [
        r#"{"taskId":"task-1","taskId":"task-1","command":"printf result"}"#,
        r#"{"server":"nessa-background","server":"other","tool":"start","arguments":{"taskId":"task-1","command":"printf result"}}"#,
        r#"{"server":"other","server":"nessa-background","tool":"start","arguments":{"taskId":"task-1","command":"printf result"}}"#,
    ] {
        assert!(
            !Arguments.matches(duplicate, &task, &command),
            "{duplicate}"
        );
    }
}

#[test]
fn background_identity_schema_and_domain_consume_the_product_contract() {
    let product: Value =
        serde_json::from_str(nessa_contract_sessions::schema::SCHEMA_JSON).unwrap();
    let identity = &product["$defs"]["SessionTool"]["properties"]["backgroundTaskId"];
    let tools = BackgroundTools::new().tools();
    let about_tasks = |tool: &&Value| tool["name"] != WAIT_FOR_SETUP;
    for tool in tools.iter().filter(about_tasks) {
        let offered = &tool["inputSchema"]["properties"]["taskId"];
        for key in ["minLength", "maxLength", "pattern"] {
            assert_eq!(offered[key], identity[key]);
        }
    }
    let limit = identity["maxLength"].as_u64().unwrap() as usize;
    assert!(BackgroundTaskId::new("a".repeat(limit)).is_ok());
    assert!(BackgroundTaskId::new("a".repeat(limit + 1)).is_err());
    for invalid in ["", "a/b", "é", "a\n"] {
        assert!(BackgroundTaskId::new(invalid).is_err());
    }
}

#[test]
fn spec_wtsetup_003_the_agent_waits() {
    let commands = vec!["npm ci".to_owned()];
    let trouble = SetupTrouble::DiskFull;
    let said = "ENOSPC".to_owned();
    for (stands, state) in [
        (SetupStands::Asks, "none"),
        (SetupStands::Running { at: 0 }, "running"),
        (SetupStands::Done, "done"),
        (
            SetupStands::Failed {
                at: 0,
                trouble,
                said,
            },
            "failed",
        ),
    ] {
        let setup = ChatSetup {
            commands: commands.clone(),
            folder: None,
            is_closed: false,
            stands,
        };
        let shown = render_setup(Some(&setup));
        assert_eq!(
            (&shown["state"], &shown["commands"]),
            (&json!(state), &json!(commands))
        );
        assert_eq!(shown["about"], json!(setup.told()));
    }
    assert_eq!(render_setup(None), json!({"state":"none"}));
}

#[test]
fn background_tools_ships_verified_sep2640_skill() {
    use nessa_sdk::mcp_skills::SkillFileUri;
    let tools = BackgroundTools::new();
    let catalog = tools.skills().expect("background server ships skills");
    let entry = catalog
        .get("skill://nessa-background/SKILL.md")
        .expect("nessa-background skill");
    let (_, _, bytes) = catalog.read_resource(entry.uri().as_str()).unwrap();
    entry
        .verify_file(&SkillFileUri::from(entry.uri()), bytes)
        .expect("embedded SKILL.md matches its manifest digest and frontmatter");
}
