use super::*;
// `providers` exists on Unix only, and so does everything that needs a clock
// to call it.
#[cfg(unix)]
use crate::agents::application::{AgentCredential, AgentCredentialFailure, AgentCredentialSource};
#[cfg(unix)]
use crate::agents::application::{CaptureGeneration, CaptureState, CapturedEnvironment};
#[cfg(unix)]
use crate::composition::local_auth::SystemClock;
#[cfg(unix)]
use std::ffi::OsStr;

#[cfg(unix)]
struct NoCredentials;

#[cfg(unix)]
impl AgentCredentialSource for NoCredentials {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        Ok(None)
    }
}

#[cfg(unix)]
fn no_credentials() -> Arc<dyn AgentCredentialSource> {
    Arc::new(NoCredentials)
}

/// The shared part of the configuration, with one agent under it.
fn one_agent() -> &'static str {
    r#"{"workspace":"/workspace","runtimes":{"claude":{"command":"/node","args":["/acp.js"],"model":"configured-model","toolsEnabled":true}}}"#
}

#[test]
fn the_mcp_grants_are_never_configured() {
    // Composition gives the agents their grants; a configuration naming them
    // is refused, and one that does not starts with none.
    #[cfg(unix)]
    {
        let config: AgentsConfig = serde_json::from_str(one_agent()).unwrap();
        assert!(format!("{:?}", config.stand_ins).contains("granted: false"));
        assert!(config.mcp_stand_ins.current().is_empty());
    }
    for name in ["standIns", "stand_ins", "mcpStandIns", "mcp_stand_ins"] {
        let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
        value[name] = serde_json::json!({});
        assert!(
            serde_json::from_value::<AgentsConfig>(value).is_err(),
            "{name}"
        );
    }
}

#[test]
fn agent_configuration_is_explicit_and_rejects_unknown_provider_switches() {
    let config: AgentsConfig = serde_json::from_str(one_agent()).unwrap();
    let claude = config.runtime(AgentId::CLAUDE).unwrap();
    assert!(claude.tools_enabled);
    // Whether an agent runs its own tools is stated, never defaulted: `false` is
    // the one value Codex cannot start on, so a default would have failed the
    // whole gateway for anyone who left the field out.
    let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
    value["runtimes"]["claude"]
        .as_object_mut()
        .unwrap()
        .remove("toolsEnabled");
    assert!(serde_json::from_value::<AgentsConfig>(value).is_err());
    assert_eq!(claude.output_tokens, 4096);
    assert_eq!(claude.context_tokens, 100000);
    let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
    value["backend"] = serde_json::json!("test");
    assert!(serde_json::from_value::<AgentsConfig>(value).is_err());
    let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
    value["runtimes"]["claude"]["backend"] = serde_json::json!("test");
    assert!(serde_json::from_value::<AgentsConfig>(value).is_err());
    assert!(serde_json::from_str::<AgentsConfig>(r#"{"model":"configured-model"}"#).is_err());
}

#[cfg(unix)]
#[test]
fn an_agent_is_started_by_a_command_and_its_arguments() {
    // Not a runtime and an entry script: an agent that speaks the protocol
    // itself is its own command with its own subcommand, and that could not be
    // said at all in the narrower shape.
    let value = r#"{"workspace":"/workspace","runtimes":{"codex":{"command":"/usr/local/bin/codex","args":["acp"],"model":"configured-model","toolsEnabled":true}}}"#;
    let config: AgentsConfig = serde_json::from_str(value).unwrap();
    let codex = config.runtime(AgentId::CODEX).unwrap();
    assert_eq!(
        codex.command.executable(),
        std::path::Path::new("/usr/local/bin/codex")
    );
    assert_eq!(codex.args, ["acp"]);
    // A subcommand is the agent's own vocabulary, not a file this machine is
    // asked about, so nothing here has to exist for the configuration to be
    // readable.
    assert!(codex.paths().is_empty());
    assert_eq!(config.selected().unwrap(), AgentId::CODEX);
}

/// An absolute path as *this* platform spells one.
///
/// What counts as a path this machine has to find is the platform's own
/// question, and `/harness/index.js` is not absolute on Windows — it names no
/// drive. Written as a Unix path, this test asserted that a relative argument
/// was found, which is the opposite of what it is for.
#[cfg(unix)]
fn absolute(name: &str) -> String {
    if cfg!(windows) {
        format!("C:\\{name}")
    } else {
        format!("/{name}")
    }
}

#[cfg(unix)]
#[test]
fn only_the_arguments_that_are_paths_are_this_machines_to_find() {
    let entry = absolute("harness/index.js");
    let value = serde_json::json!({
        "workspace": absolute("workspace"),
        "runtimes": {"claude": {
            "command": absolute("node"),
            "args": [&entry, "--flag", "relative/path"],
            "model": "m",
            "toolsEnabled": true,
        }},
    });
    let config: AgentsConfig = serde_json::from_value(value).unwrap();
    assert_eq!(
        config.runtime(AgentId::CLAUDE).unwrap().paths(),
        [std::path::PathBuf::from(entry)]
    );
}

#[cfg(unix)]
#[test]
fn the_only_configured_agent_needs_no_choosing() {
    let config: AgentsConfig = serde_json::from_str(one_agent()).unwrap();
    assert_eq!(config.selected().unwrap(), AgentId::CLAUDE);
}

#[cfg(unix)]
#[test]
fn a_second_agent_makes_the_choice_between_them_a_thing_to_state() {
    // Answering this by picking the first one would put a person's next
    // conversation on an agent they never named, which is the whole reason the
    // choice exists.
    let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
    value["runtimes"]["codex"] = serde_json::json!({"command":"/node","args":["/codex.js"],"model":"configured-model","toolsEnabled":true});
    let config: AgentsConfig = serde_json::from_value(value.clone()).unwrap();
    assert!(config.selected().is_err());
    value["selected"] = serde_json::json!("codex");
    let config: AgentsConfig = serde_json::from_value(value).unwrap();
    assert_eq!(config.selected().unwrap(), AgentId::CODEX);
}

#[cfg(unix)]
#[test]
fn a_selection_is_never_honoured_past_what_is_configured() {
    for selected in ["codex", "gemini", ""] {
        let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
        value["selected"] = serde_json::json!(selected);
        let config: AgentsConfig = serde_json::from_value(value).unwrap();
        assert!(config.selected().is_err(), "{selected:?}");
    }
}

#[cfg(unix)]
#[test]
fn an_agent_name_with_no_adapter_is_reported_rather_than_skipped() {
    // Skipping it would leave that agent missing from setup, which reads as an
    // agent that is not installed on a machine where it is.
    let mut value: serde_json::Value = serde_json::from_str(one_agent()).unwrap();
    value["runtimes"]["gemini"] = serde_json::json!({"command":"/node","args":["/gemini.js"],"model":"configured-model","toolsEnabled":true});
    let config: AgentsConfig = serde_json::from_value(value).unwrap();
    assert_eq!(config.unknown(), Some("gemini"));
    let refused = config.selected().unwrap_err().to_string();
    assert!(refused.contains("gemini"), "{refused}");
}

#[cfg(unix)]
#[test]
fn a_configuration_naming_no_agent_starts_nothing() {
    let value = r#"{"workspace":"/workspace"}"#;
    let config: AgentsConfig = serde_json::from_str(value).unwrap();
    assert!(config.agents().is_empty());
    assert!(config.selected().is_err());
}

#[test]
fn whether_an_agent_runs_its_own_tools_is_asked_of_that_agent_alone() {
    // Shared, one operator turning tools off for Claude would take the server
    // down over Codex, which has no text-only mode and refuses to be built
    // without them — an agent they were not configuring at all.
    let value = r#"{"workspace":"/workspace","selected":"claude","runtimes":{
        "claude":{"command":"/node","args":["/acp.js"],"model":"m","toolsEnabled":false},
        "codex":{"command":"/codex","args":["acp"],"model":"m","toolsEnabled":true}}}"#;
    let config: AgentsConfig = serde_json::from_str(value).unwrap();
    assert!(!config.runtime(AgentId::CLAUDE).unwrap().tools_enabled);
    assert!(config.runtime(AgentId::CODEX).unwrap().tools_enabled);
}

#[cfg(unix)]
#[test]
fn no_agent_is_told_how_to_sign_itself_in() {
    // Codex's adapter will sign itself in from an environment key if the launch
    // names `DEFAULT_AUTH_REQUEST`, which is the obvious way to make an
    // environment-only key work. It does it by *logging in*: the key is written
    // in plaintext into the user's own `auth.json` under `CODEX_HOME`, where it
    // outlives the variable and is then preferred over it. Rotating the
    // variable afterwards leaves the agent sending the old key while this
    // server reports it ready.
    //
    // A gateway starting an agent must not move the operator's credential onto
    // the user's disk, so nothing here names a sign-in method. Checked against
    // the pinned adapter rather than reasoned about, including that the
    // `ephemeral` credential store does not avoid the write.
    for agent in nessa_types::agents::vendors::ids() {
        let named: Vec<_> = launch_environment(agent, &uncaptured())
            .into_keys()
            .collect();
        assert!(
            !named.contains(&OsString::from("DEFAULT_AUTH_REQUEST")),
            "{}: a launch that signs the agent in writes the key to the user's disk",
            agent.name(),
        );
    }
}

#[cfg(unix)]
#[test]
fn each_agent_inherits_the_directory_variables_it_resolves_its_own_configuration_from() {
    // Every name asked for is answered, so what the assertions see is the key
    // selection rather than whatever this machine happens to have set.
    let present = |key: &str| Some(OsString::from(format!("/fixture/{key}")));
    let inherited = |agent| -> Vec<String> {
        inherited_environment(agent, None, present)
            .keys()
            .map(|key| key.to_string_lossy().into_owned())
            .collect()
    };

    let opencode = inherited(AgentId::OPENCODE);
    // Shared composition gathers the XDG variables OpenCode would otherwise
    // resolve config, data, cache and state from. The OpenCode SDK adapter treats
    // these values as untrusted launch input and replaces all four with private
    // roots before process spawn; this test covers only the shared collection
    // boundary.
    for key in [
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
    ] {
        assert!(opencode.contains(&key.to_owned()), "{opencode:?}");
    }
    // And is handed no pointer into another vendor's configuration.
    for key in ["CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
        assert!(!opencode.contains(&key.to_owned()), "{opencode:?}");
    }

    let claude = inherited(AgentId::CLAUDE);
    assert!(
        claude.contains(&"CLAUDE_CONFIG_DIR".to_owned()),
        "{claude:?}"
    );
    let codex = inherited(AgentId::CODEX);
    assert!(codex.contains(&"CODEX_HOME".to_owned()), "{codex:?}");
    // The XDG variables are general-purpose, so shared composition collects them
    // only for OpenCode. An agent with a directory variable of its own has no
    // reason to receive them at this boundary.
    for other in [claude, codex] {
        assert!(!other.contains(&"XDG_CONFIG_HOME".to_owned()), "{other:?}");
    }

    // Every agent needs the same handful to start at all. `PATH` is not among
    // them because it is not inherited: `agent_search_path` decides it and
    // `the_agent_is_launched_with_the_path_that_rule_chose` is what holds that
    // end. Passing `None` above is what makes this the inherited set alone.
    for agent in [AgentId::CLAUDE, AgentId::CODEX, AgentId::OPENCODE] {
        let shared = inherited(agent);
        for key in ["HOME", "USER", "LOGNAME", "TMPDIR"] {
            assert!(shared.contains(&key.to_owned()), "{agent:?}: {shared:?}");
        }
        assert!(
            !shared.contains(&"PATH".to_owned()),
            "{agent:?}: {shared:?}"
        );
    }
}

#[cfg(unix)]
fn two_agents(root: &Path, selected: &str, missing: AgentId) -> (AgentsConfig, std::path::PathBuf) {
    let workspace = root.join("workspace");
    nessa_local_storage::create_directory(&workspace).unwrap();
    let mut runtimes = serde_json::Map::new();
    for agent in [AgentId::CLAUDE, AgentId::OPENCODE] {
        let command = root.join(agent.name());
        if agent != missing {
            std::fs::write(&command, "fixture").unwrap();
        }
        runtimes.insert(
            agent.name().to_owned(),
            serde_json::json!({
                "command": command,
                "args": [],
                "model": if agent == AgentId::CLAUDE { "claude-sonnet-5" } else { "opencode/minimax-m3" },
                "toolsEnabled": true,
            }),
        );
    }
    let config = serde_json::from_value(serde_json::json!({
        "workspace": workspace,
        "selected": selected,
        "runtimes": runtimes,
    }))
    .unwrap();
    (config, root.join("conversations"))
}

/// One agent that cannot be built does not take the others down with it.
///
/// What `build::provider` refuses on is local to one agent — a command that is
/// not there, a model its vendor does not serve — and none of it says anything
/// about the rest. Before this, a person with Claude installed and Opencode
/// merely configured got a gateway that would not start, with a message about
/// Opencode and no way to reach the page that would have installed it.
// `providers` is Unix-only; on other platforms it refuses outright.
#[cfg(unix)]
#[test]
fn an_agent_that_cannot_be_built_does_not_take_the_others_with_it() {
    let root = tempfile::tempdir().unwrap();
    let (config, conversations) = two_agents(root.path(), "claude", AgentId::OPENCODE);
    nessa_local_storage::create_directory(&conversations).unwrap();

    let built = providers(
        &config,
        &conversations,
        Arc::new(SystemClock),
        Arc::new(NoImages),
        no_credentials(),
        &HashSet::new(),
        nessa_telemetry::Telemetry::off(),
        Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        None,
        Arc::new(nessa_types::agents::launch::AdmitAll),
        Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        uncaptured(),
    )
    .unwrap();
    // Absent rather than present-and-broken: the conversation service answers a
    // missing agent with `AgentNotConfigured`, which reaches the one client that
    // asked for it and leaves every other conversation alone.
    assert!(built.providers.contains_key(&AgentId::CLAUDE));
    assert!(!built.providers.contains_key(&AgentId::OPENCODE));
    // Each agent built registers how it deletes its own record of a session,
    // at the one place composition registers them; one not built does not.
    assert!(built.erasers.handles(AgentId::CLAUDE));
    assert!(!built.erasers.handles(AgentId::OPENCODE));
}

/// Fixed composition builds every configured bundled provider.
///
/// OpenCode is deliberately absent here: its static profile and fresh launch
/// evidence are joined by `CurrentAgentResolver` inside a supervised cold slot.
// `providers` is Unix-only; on other platforms it refuses outright.
#[cfg(unix)]
#[test]
fn every_configured_bundled_agent_that_can_be_built_is() {
    let root = tempfile::tempdir().unwrap();
    let (config, conversations) = two_agents(root.path(), "claude", AgentId::CLAUDE);
    std::fs::write(root.path().join(AgentId::CLAUDE.name()), "fixture").unwrap();
    nessa_local_storage::create_directory(&conversations).unwrap();

    let built = providers(
        &config,
        &conversations,
        Arc::new(SystemClock),
        Arc::new(NoImages),
        no_credentials(),
        &HashSet::new(),
        nessa_telemetry::Telemetry::off(),
        Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        None,
        Arc::new(nessa_types::agents::launch::AdmitAll),
        Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        uncaptured(),
    )
    .unwrap();
    assert_eq!(built.providers.len(), 1);
    assert!(built.providers.contains_key(&AgentId::CLAUDE));
    assert!(!built.providers.contains_key(&AgentId::OPENCODE));
    // The fixed agents register their erasers here; OpenCode's is registered
    // where its current generation is resolved, not by this fixed build.
    assert!(built.erasers.handles(AgentId::CLAUDE));
    assert!(!built.erasers.handles(AgentId::OPENCODE));
}

/// Deleting Claude's own record of a session launches Claude with the
/// credential read at that launch, as an opening does: a store that cannot be
/// read refuses the ask before any process starts.
#[cfg(unix)]
#[tokio::test]
async fn claude_is_asked_to_delete_a_session_with_the_credential_read_then() {
    use crate::conversation::application::{ConversationError, ProviderSessionHandler};
    use nessa_sdk::{
        application::agent_execution::agents::AgentError,
        domain::agent_execution::sessions::ExecutionSessionId,
    };
    struct Unreadable;
    impl AgentCredentialSource for Unreadable {
        fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
            Err(AgentCredentialFailure::Unavailable)
        }
    }
    let root = tempfile::tempdir().unwrap();
    let (config, conversations) = two_agents(root.path(), "claude", AgentId::CLAUDE);
    std::fs::write(root.path().join(AgentId::CLAUDE.name()), "fixture").unwrap();
    nessa_local_storage::create_directory(&conversations).unwrap();
    let built = providers(
        &config,
        &conversations,
        Arc::new(SystemClock),
        Arc::new(NoImages),
        Arc::new(Unreadable),
        &HashSet::new(),
        nessa_telemetry::Telemetry::off(),
        Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        None,
        Arc::new(nessa_types::agents::launch::AdmitAll),
        Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        uncaptured(),
    )
    .unwrap();
    let Ok(ProviderSessionHandler::Ask(eraser)) = built.erasers.handler(Some(AgentId::CLAUDE))
    else {
        panic!("Claude's eraser is registered");
    };
    assert!(matches!(
        eraser
            .erase(ExecutionSessionId::new("provider-session").unwrap())
            .await,
        Err(ConversationError::Agent(AgentError::Configuration(_)))
    ));
}

/// The packaged OpenCode policy validates against the catalog Nessa ships.
#[cfg(unix)]
#[test]
fn packaged_opencode_policy_validates_against_the_catalog_nessa_ships() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    let command = root.path().join("opencode");

    let config: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": workspace,
        "selected": "opencode",
        "runtimes": {"opencode": {
            "command": command,
            "args": ["acp"],
            "model": "opencode/minimax-m3",
            "toolsEnabled": true,
        }},
    }))
    .unwrap();

    let runtime = config.runtime(AgentId::OPENCODE).unwrap();
    assert!(validate_keyed_policy(AgentId::OPENCODE, &shipped_catalog(), runtime).is_ok());
}

#[cfg(unix)]
fn shipped_catalog() -> std::sync::Arc<nessa_catalog::application::CatalogSnapshot> {
    nessa_catalog::application::CatalogReader::current(
        &nessa_catalog::infrastructure::baseline().unwrap(),
    )
}

#[cfg(unix)]
fn images_for(agent: AgentId, model: &str) -> Option<ImageInputLimits> {
    use nessa_attachments::infrastructure::ModelImageLimits;
    CatalogImageLimits(std::sync::Arc::new(
        nessa_catalog::infrastructure::baseline().unwrap(),
    ))
    .image_limits(&nessa_attachments::domain::ImageModel::new(agent, model))
}

#[cfg(unix)]
#[test]
fn no_opencode_model_nessa_ships_can_be_sent_an_image() {
    for model in [
        "opencode/nemotron-3-ultra-free",
        "opencode/big-pickle",
        "opencode/mimo-v2.5-free",
        "opencode/minimax-m3",
    ] {
        assert_eq!(images_for(AgentId::OPENCODE, model), None, "{model}");
    }
}

#[cfg(unix)]
#[test]
fn spec_catalog_010_per_model_images() {
    use nessa_sdk::domain::common::value_objects::ImageMediaType;

    assert!(images_for(AgentId::CLAUDE, "claude-sonnet-5").is_some());
    assert_eq!(images_for(AgentId::OPENCODE, "opencode/minimax-m3"), None);
    assert!(images_for(AgentId::CODEX, "gpt-5.6-terra").is_some());
    for id in ["gpt-6-astra", "gpt-5.6-sol", "gpt-5.6-luna"] {
        let limits = images_for(AgentId::CODEX, id).unwrap();
        assert_eq!(limits.max_encoded_bytes(), 5_000_000);
        assert_eq!(limits.max_raw_bytes(), 3_750_000);
        assert_eq!(limits.target_long_edge_px(), 2048);
        assert_eq!(
            limits.media_types(),
            &[ImageMediaType::Png, ImageMediaType::Jpeg]
        );
    }
    assert_eq!(images_for(AgentId::CLAUDE, "no-such-model"), None);
}

#[cfg(unix)]
#[test]
fn spec_catalog_010_limits_no_image_can_be_prepared_in_are_no_images() {
    use nessa_catalog::application::CatalogInputs;
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let model = |id: &str, media_types: &[&str]| {
        serde_json::json!({
            "provider": "anthropic",
            "modelId": id,
            "displayName": id,
            "input": { "text": true, "image": true, "audio": false },
            "imageInput": {
                "mediaTypes": media_types,
                "maxEncodedBytes": 5000000,
                "maxEdgePx": 8000,
                "manyImagesMaxEdgePx": 2000,
                "nativeLongEdgePx": 1568
            },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true,
            "reasoning": null,
            "fastMode": false,
            "maxContextWindowTokens": 200000,
            "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-06",
            "documentationUrl": "https://example.com/model"
        })
    };
    let price = |id: &str| {
        serde_json::json!({
            "provider": "anthropic",
            "model": id,
            "input": 1000000,
            "cacheRead": 100000,
            "cacheWrite": { "5m": 1250000 },
            "output": 5000000,
            "serverToolUse": 0,
            "maxOutputTokens": 32000,
            "maxServerToolUses": 0,
            "maxInputTokens": 200000
        })
    };
    let document = serde_json::json!({
        "models": [model("claude-webp-only", &["image/webp"]), model("claude-png", &["image/png"])],
        "prices": [price("claude-webp-only"), price("claude-png")]
    });
    let snapshot = nessa_catalog::application::Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs
            .members(Some(&serde_json::to_vec(&document).unwrap()))
            .unwrap(),
        nessa_catalog::domain::OverrideState::None,
    );
    let snapshot = nessa_catalog::application::CatalogReader::current(&snapshot);
    assert_eq!(
        image_limits_for(&snapshot, AgentId::CLAUDE, "claude-webp-only"),
        None
    );
    assert!(image_limits_for(&snapshot, AgentId::CLAUDE, "claude-png").is_some());
}

#[cfg(unix)]
#[test]
fn spec_catalog_009_fingerprint_inputs() {
    use nessa_catalog::application::CatalogInputs;
    let sdk = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../nessa-sdk/Cargo.toml"
    ))
    .unwrap();
    assert!(
        !sdk.contains("nessa-catalog"),
        "the restoration fingerprint lives in nessa-sdk, which cannot name a catalog type"
    );
    let root = tempfile::tempdir().unwrap();
    let config: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": root.path().join("workspace"),
        "selected": "opencode",
        "runtimes": {"opencode": {
            "command": root.path().join("opencode"),
            "args": ["acp"],
            "model": "opencode/minimax-m3",
            "toolsEnabled": true,
            "contextTokens": 100000,
            "outputTokens": 8000,
        }},
    }))
    .unwrap();
    let runtime = config.runtime(AgentId::OPENCODE).unwrap();
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let price = |id: &str| {
        serde_json::json!({
            "provider": "openai", "model": id, "input": 1000000, "cacheRead": 100000,
            "cacheWrite": {}, "output": 8000000, "serverToolUse": 0,
            "maxOutputTokens": 64000, "maxServerToolUses": 0, "maxInputTokens": 400000
        })
    };
    let document = serde_json::json!({
        "models": [{
            "provider": "openai", "modelId": "gpt-eval-added", "displayName": "Added",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true, "reasoning": { "effortLevels": ["low", "high"] },
            "fastMode": false, "maxContextWindowTokens": 400000, "maxOutputTokens": 64000,
            "knowledgeCutoff": "2026-06", "documentationUrl": "https://example.com/model"
        }],
        "prices": [price("gpt-eval-added")],
        "runtimes": { "codex": { "minCliVersion": "2.0.0", "blockedCliVersions": ["0.154.0"] } }
    });
    let overridden = nessa_catalog::application::CatalogReader::current(
        &nessa_catalog::application::Catalog::start(
            inputs.revision(),
            inputs.source(),
            inputs
                .members(Some(&serde_json::to_vec(&document).unwrap()))
                .unwrap(),
            nessa_catalog::domain::OverrideState::None,
        ),
    );
    let baseline = shipped_catalog();
    assert_ne!(baseline.prices().digest(), overridden.prices().digest());
    let configured = TokenLimits::new(100000, 8000).unwrap();
    for snapshot in [baseline, overridden] {
        let policy = validate_keyed_policy(AgentId::OPENCODE, &snapshot, runtime).unwrap();
        assert_eq!(policy.limits, configured);
    }
}

/// Fixed provider composition does not project OpenCode availability.
///
/// Readiness distinguishes missing runtime evidence from invalid static policy
/// in `CurrentAgentResolver`, where the two facts are observed coherently.
// `providers` is Unix-only; on other platforms it refuses outright.
#[cfg(unix)]
#[test]
fn fixed_provider_composition_defers_opencode_without_marking_it_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let (config, conversations) = two_agents(root.path(), "claude", AgentId::OPENCODE);
    nessa_local_storage::create_directory(&conversations).unwrap();

    let built = providers(
        &config,
        &conversations,
        Arc::new(SystemClock),
        Arc::new(NoImages),
        no_credentials(),
        &HashSet::new(),
        nessa_telemetry::Telemetry::off(),
        Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        None,
        Arc::new(nessa_types::agents::launch::AdmitAll),
        Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        uncaptured(),
    )
    .unwrap();
    assert!(!built.providers.contains_key(&AgentId::OPENCODE));
    assert!(
        built.unavailable.is_empty(),
        "an agent that is merely not installed is not unstartable; it is not installed"
    );
}

/// The agent the installation is set to use is the exception.
///
/// A server that cannot start a conversation on the agent it is set to is not a
/// degraded server, so that one is still fatal — and saying so at startup is
/// the only place it can be said, since the alternative is a gateway that
/// refuses the first conversation anybody opens.
// `providers` is Unix-only; on other platforms it refuses outright.
#[cfg(unix)]
#[test]
fn the_selected_agent_failing_to_build_is_still_fatal() {
    let root = tempfile::tempdir().unwrap();
    let (config, conversations) = two_agents(root.path(), "opencode", AgentId::OPENCODE);
    nessa_local_storage::create_directory(&conversations).unwrap();

    assert!(providers(
        &config,
        &conversations,
        Arc::new(SystemClock),
        Arc::new(NoImages),
        no_credentials(),
        &HashSet::new(),
        nessa_telemetry::Telemetry::off(),
        Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        None,
        Arc::new(nessa_types::agents::launch::AdmitAll),
        Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        uncaptured(),
    )
    .is_err());
}

#[cfg(unix)]
fn uncaptured() -> Capture {
    crate::agents::application::HostEnvironment::current(
        &crate::agents::application::UncapturedEnvironment::default(),
    )
}

#[cfg(unix)]
fn captured(path: &[&str]) -> Capture {
    Capture {
        generation: CaptureGeneration::FIRST,
        state: CaptureState::Ready(Arc::new(CapturedEnvironment::new(
            path.iter().map(PathBuf::from).collect(),
            BTreeMap::new(),
            BTreeMap::new(),
            Vec::new(),
        ))),
    }
}

#[cfg(unix)]
#[test]
fn the_agent_takes_the_captured_path_then_what_the_process_adds() {
    assert_eq!(
        agent_search_path(
            &captured(&["/opt/homebrew/bin", "/usr/bin", "/bin"]),
            Some("/usr/bin:/bin:/usr/sbin:/sbin:relative".into()),
        ),
        Some("/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin".into())
    );
}

#[cfg(unix)]
#[test]
fn without_a_ready_capture_the_process_keeps_its_own() {
    assert_eq!(
        agent_search_path(&uncaptured(), Some("/Users/me/.cargo/bin:/usr/bin".into())),
        Some("/Users/me/.cargo/bin:/usr/bin".into())
    );
    let in_flight = Capture {
        generation: CaptureGeneration::FIRST,
        state: CaptureState::InFlight,
    };
    assert_eq!(
        agent_search_path(&in_flight, Some("/usr/bin".into())),
        Some("/usr/bin".into())
    );
}

#[cfg(unix)]
#[test]
fn an_empty_variable_is_not_a_path() {
    assert_eq!(agent_search_path(&uncaptured(), Some("".into())), None);
    assert_eq!(agent_search_path(&uncaptured(), None), None);
    assert_eq!(agent_search_path(&captured(&[]), Some("".into())), None);
}

#[cfg(unix)]
#[test]
fn the_agent_is_launched_with_the_captured_path() {
    let launched = launch_environment(AgentId::CODEX, &captured(&["/opt/homebrew/bin"]));
    assert!(launched
        .get(OsStr::new("PATH"))
        .is_some_and(|path| path.to_string_lossy().starts_with("/opt/homebrew/bin")));
}

#[cfg(unix)]
#[test]
fn the_agent_is_launched_with_the_path_that_rule_chose() {
    let launched = inherited_environment(
        AgentId::CODEX,
        Some("/opt/homebrew/bin".into()),
        |key: &str| std::env::var_os(key),
    );
    assert_eq!(
        launched.get(OsStr::new("PATH")),
        Some(&OsString::from("/opt/homebrew/bin"))
    );
    assert!(
        !inherited_environment(AgentId::CODEX, None, |key: &str| std::env::var_os(key))
            .contains_key(OsStr::new("PATH"))
    );
}

/// An image source none of these tests reads.
///
/// `providers` hands one to every agent it builds; what is asserted above is
/// which agents got built, and nothing here ever prompts, so a source that
/// panics if read is the honest stand-in.
#[cfg(unix)]
struct NoImages;
#[cfg(unix)]
impl nessa_sdk::application::agent_execution::providers::UserImageSource for NoImages {
    fn read(
        &self,
        _: nessa_sdk::domain::agent_execution::prompts::ImageReference,
    ) -> nessa_sdk::application::agent_execution::providers::UserImageFuture<'_> {
        unreachable!("no test here prompts an agent")
    }
}

#[cfg(unix)]
fn provider_capture() -> Capture {
    Capture {
        generation: CaptureGeneration::FIRST,
        state: CaptureState::Ready(Arc::new(CapturedEnvironment::new(
            Vec::new(),
            BTreeMap::from([
                ("CLAUDE_CODE_USE_BEDROCK".to_owned(), "1".to_owned()),
                ("AWS_PROFILE".to_owned(), "work".to_owned()),
            ]),
            BTreeMap::from([("HTTPS_PROXY".to_owned(), "http://proxy:3128".to_owned())]),
            vec!["AWS_SECRET_ACCESS_KEY".to_owned()],
        ))),
    }
}

#[cfg(unix)]
#[test]
fn spec_hostrt_006_bedrock_by_shell() {
    let gateway = |key: &str| match key {
        "AWS_PROFILE" => Some(OsString::from("gateway")),
        "AWS_REGION" => Some(OsString::from("eu-west-1")),
        "AWS_SECRET_ACCESS_KEY" => Some(OsString::from("never")),
        _ => None,
    };
    let launched = shell_environment(AgentId::CLAUDE, &provider_capture(), gateway);
    assert_eq!(
        launched,
        BTreeMap::from([
            (OsString::from("AWS_PROFILE"), OsString::from("work")),
            (OsString::from("AWS_REGION"), OsString::from("eu-west-1")),
            (OsString::from("CLAUDE_CODE_USE_BEDROCK"), OsString::from("1")),
            (OsString::from("HTTPS_PROXY"), OsString::from("http://proxy:3128")),
        ]),
        "the capture wins, the gateway's own value fills a name it lacks, and no credential value is passed"
    );
    let unsettled = shell_environment(AgentId::CLAUDE, &uncaptured(), gateway);
    assert_eq!(
        unsettled.get(OsStr::new("AWS_PROFILE")),
        Some(&OsString::from("gateway")),
        "without a capture the gateway's own environment decides"
    );
    assert!(
        shell_environment(AgentId::CODEX, &provider_capture(), gateway)
            .keys()
            .all(|name| name == "HTTPS_PROXY")
    );
}

#[cfg(unix)]
#[test]
fn spec_hostrt_006_user_settings_set_selectors_and_pass_the_rest_unhashed() {
    let settings = crate::agents::infrastructure::UserSettings {
        env: BTreeMap::from([
            ("AWS_REGION".to_owned(), "us-west-2".to_owned()),
            ("HTTPS_PROXY".to_owned(), "http://settings:8080".to_owned()),
            ("AWS_BEARER_TOKEN_BEDROCK".to_owned(), "secret".to_owned()),
            ("ANTHROPIC_SMALL_FAST_MODEL".to_owned(), "haiku".to_owned()),
        ]),
        session: serde_json::Map::from_iter([(
            "modelOverrides".to_owned(),
            serde_json::json!({"claude-sonnet-5": "arn:x"}),
        )]),
    };
    let mut process = BTreeMap::from([
        (OsString::from("AWS_REGION"), OsString::from("eu-west-1")),
        (
            OsString::from("HTTPS_PROXY"),
            OsString::from("http://captured:3128"),
        ),
    ]);
    let mut credentials = BTreeMap::new();
    let forwarded = build::user_settings(AgentId::CLAUDE, settings, &mut process, &mut credentials);
    assert_eq!(
        process.get(OsStr::new("AWS_REGION")),
        Some(&OsString::from("us-west-2"))
    );
    assert_eq!(
        process.get(OsStr::new("HTTPS_PROXY")),
        Some(&OsString::from("http://settings:8080"))
    );
    assert_eq!(
        forwarded.environment.keys().collect::<Vec<_>>(),
        [
            OsStr::new("ANTHROPIC_SMALL_FAST_MODEL"),
            OsStr::new("AWS_BEARER_TOKEN_BEDROCK")
        ]
    );
    assert!(!process.contains_key(OsStr::new("AWS_BEARER_TOKEN_BEDROCK")));
    assert!(forwarded.session.contains_key("modelOverrides"));
}

#[cfg(unix)]
#[test]
fn spec_hostrt_006_vertex_by_settings() {
    let settings = crate::agents::infrastructure::UserSettings {
        env: BTreeMap::from([
            ("CLAUDE_CODE_USE_VERTEX".to_owned(), "1".to_owned()),
            ("CLOUD_ML_REGION".to_owned(), "us-east5".to_owned()),
            (
                "ANTHROPIC_VERTEX_PROJECT_ID".to_owned(),
                "settings-project".to_owned(),
            ),
        ]),
        session: serde_json::Map::from_iter([(
            "gcpAuthRefresh".to_owned(),
            serde_json::json!("gcloud auth application-default login"),
        )]),
    };
    let mut process = BTreeMap::from([(
        OsString::from("ANTHROPIC_VERTEX_PROJECT_ID"),
        OsString::from("shell-project"),
    )]);
    let mut credentials = BTreeMap::new();
    let forwarded = build::user_settings(AgentId::CLAUDE, settings, &mut process, &mut credentials);
    assert_eq!(
        process,
        BTreeMap::from([
            (
                OsString::from("ANTHROPIC_VERTEX_PROJECT_ID"),
                OsString::from("settings-project")
            ),
            (
                OsString::from("CLAUDE_CODE_USE_VERTEX"),
                OsString::from("1")
            ),
            (
                OsString::from("CLOUD_ML_REGION"),
                OsString::from("us-east5")
            ),
        ])
    );
    assert!(forwarded.environment.is_empty());
    assert_eq!(
        forwarded.session.get("gcpAuthRefresh"),
        Some(&serde_json::json!("gcloud auth application-default login"))
    );
}

#[cfg(unix)]
#[test]
fn spec_hostrt_008_an_account_reads_its_own_folder_settings() {
    let account = BTreeMap::from([
        (
            OsString::from("CLAUDE_CONFIG_DIR"),
            OsString::from("/accounts/work"),
        ),
        (OsString::from("HOME"), OsString::from("/home/me")),
    ]);
    assert_eq!(
        crate::agents::infrastructure::account_folder(AgentId::CLAUDE, &account),
        Some(PathBuf::from("/accounts/work"))
    );
    let default = BTreeMap::from([(OsString::from("HOME"), OsString::from("/home/me"))]);
    assert_eq!(
        crate::agents::infrastructure::account_folder(AgentId::CLAUDE, &default),
        Some(PathBuf::from("/home/me/.claude"))
    );
    assert_eq!(
        crate::agents::infrastructure::account_folder(AgentId::KIRO, &default),
        None
    );
}

#[cfg(unix)]
#[test]
fn spec_hostrt_008_account_folder_decides_provider() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let work = root.path().join("work");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        home.join(".claude/settings.json"),
        r#"{"env":{"CLAUDE_CODE_USE_BEDROCK":"1","FROM":"default"},"modelOverrides":{"a":"b"}}"#,
    )
    .unwrap();
    std::fs::write(
        work.join("settings.json"),
        r#"{"env":{"CLAUDE_CODE_USE_VERTEX":"1","FROM":"work"}}"#,
    )
    .unwrap();
    let launch = |account: Option<&crate::agents::application::AccountLaunch>| {
        let mut environment = build::environment(AgentId::CLAUDE, &uncaptured(), BTreeMap::new());
        environment.process.remove(OsStr::new("CLAUDE_CONFIG_DIR"));
        environment
            .process
            .remove(OsStr::new("CLAUDE_CODE_USE_BEDROCK"));
        environment
            .process
            .remove(OsStr::new("CLAUDE_CODE_USE_VERTEX"));
        environment
            .process
            .insert("HOME".into(), home.clone().into_os_string());
        build::on_account(AgentId::CLAUDE, account, environment, |_| None)
    };
    let (default, default_settings) = launch(None);
    assert_eq!(
        default.process.get(OsStr::new("CLAUDE_CODE_USE_BEDROCK")),
        Some(&OsString::from("1"))
    );
    assert_eq!(
        default_settings.environment.get(OsStr::new("FROM")),
        Some(&OsString::from("default"))
    );
    let account = crate::agents::application::AccountLaunch {
        agent: AgentId::CLAUDE,
        id: nessa_types::agents::accounts::AgentAccountId::parse("acct_abcdefghij").unwrap(),
        kind: nessa_types::agents::AccountKind::Folder,
        home: Some(work.clone()),
        key: None,
    };
    let (on_work, work_settings) = launch(Some(&account));
    assert!(!on_work
        .process
        .contains_key(OsStr::new("CLAUDE_CODE_USE_BEDROCK")));
    assert_eq!(
        on_work.process.get(OsStr::new("CLAUDE_CODE_USE_VERTEX")),
        Some(&OsString::from("1"))
    );
    assert_eq!(
        work_settings.environment.get(OsStr::new("FROM")),
        Some(&OsString::from("work"))
    );
    assert!(work_settings.session.is_empty());
}

#[cfg(unix)]
#[test]
fn spec_hostrt_006_codex_takes_its_own_endpoint_from_the_login_shell_as_the_terminal_does() {
    let capture = Capture {
        generation: CaptureGeneration::FIRST,
        state: CaptureState::Ready(Arc::new(CapturedEnvironment::new(
            Vec::new(),
            BTreeMap::from([
                (
                    "OPENAI_BASE_URL".to_owned(),
                    "https://proxy.example/v1".to_owned(),
                ),
                ("CLAUDE_CODE_USE_BEDROCK".to_owned(), "1".to_owned()),
            ]),
            BTreeMap::new(),
            Vec::new(),
        ))),
    };
    let launched = shell_environment(AgentId::CODEX, &capture, |_| None);
    assert_eq!(
        launched,
        BTreeMap::from([(
            OsString::from("OPENAI_BASE_URL"),
            OsString::from("https://proxy.example/v1")
        )])
    );
}

#[cfg(unix)]
#[test]
fn spec_hostrt_013_the_selected_codex_providers_key_reaches_the_default_account_only() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let work = root.path().join("work");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let provider = "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"CORP_KEY\"\n";
    std::fs::write(home.join(".codex/config.toml"), provider).unwrap();
    std::fs::write(work.join("config.toml"), provider).unwrap();
    let launch = |account: Option<&crate::agents::application::AccountLaunch>| {
        let mut environment = build::environment(AgentId::CODEX, &uncaptured(), BTreeMap::new());
        environment.process.remove(OsStr::new("CODEX_HOME"));
        environment
            .process
            .insert("HOME".into(), home.clone().into_os_string());
        build::on_account(AgentId::CODEX, account, environment, |name| {
            ["CORP_KEY", "OTHER_KEY"]
                .contains(&name)
                .then(|| OsString::from("gateway's"))
        })
        .0
    };
    let default = launch(None);
    assert_eq!(
        default.credentials,
        BTreeMap::from([(OsString::from("CORP_KEY"), OsString::from("gateway's"))])
    );
    assert!(!default.process.contains_key(OsStr::new("CORP_KEY")));
    let account = crate::agents::application::AccountLaunch {
        agent: AgentId::CODEX,
        id: nessa_types::agents::accounts::AgentAccountId::parse("acct_abcdefghij").unwrap(),
        kind: nessa_types::agents::AccountKind::Folder,
        home: Some(work.clone()),
        key: None,
    };
    let on_work = launch(Some(&account));
    assert!(!on_work.credentials.contains_key(OsStr::new("CORP_KEY")));
    assert!(!on_work.process.contains_key(OsStr::new("CORP_KEY")));
}

#[cfg(unix)]
#[test]
fn spec_catalog_010_registered_launch_uses_only_configured_metadata() {
    use nessa_catalog::application::{Catalog, CatalogInputs, CatalogReader, CatalogSources};
    use nessa_catalog::domain::OverrideState;
    use nessa_sdk::infrastructure::acp::vendors::discovery::read_model_choices;
    use serde_json::json;

    let agent = AgentId::CODEX;
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let known = "gpt-6-astra";
    let session = json!({"configOptions":[{"id":"model","type":"select","options":[
        {"value":known,"name":"Known"}, {"value":"local","name":"Local"}
    ]}]});
    let native = json!({"data":[{"model":known,"inputModalities":["text"]}]});
    let choices = read_model_choices(agent, &session, true, Some(&native)).unwrap();
    let sources = CatalogSources {
        discovery: [(agent, choices)].into(),
        ..Default::default()
    };
    let snapshot = Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs.members_with(None, &sources).unwrap(),
        OverrideState::None,
    )
    .current();

    assert!(image_limits_for(&snapshot, agent, known).is_none());
    assert!(model_by_id(agent, &snapshot, known, true)
        .unwrap()
        .image_input()
        .is_some());
    assert!(model_by_id(agent, &snapshot, "local", true).is_err());
    assert!(model_by_id(agent, &snapshot, "local", false).is_ok());
}
