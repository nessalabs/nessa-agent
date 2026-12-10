use nessa_agent_launch::protocol::{
    HelperAnswer, HelperRefusal, MintAnswer, MintRefusal, MintRequest, OriginKind, Payer,
    PayerKind, TurnAccounts, TurnTokenClaims, RUNNER_EGRESS_PROXY, RUNNER_MODEL_BASE_URL,
    RUNNER_NO_PROXY,
};
use nessa_agent_launch::spec::{
    config_file, environment, fingerprint, fixed_text, launch_spec, process_environment,
    AgentLaunchSpec, EgressProvider, LaunchAgent, Placeholder, SessionSettings, HELPER_TTL_MS,
};
use nessa_agent_launch::vendors::{
    claude::VERSION as CLAUDE_ACP_VERSION, codex::VERSION as CODEX_ACP_VERSION, CodexDelivery,
    CODEX_DELIVERY,
};

fn codex_config_file(spec: &AgentLaunchSpec, at: &dyn Fn(Placeholder) -> String) -> Option<String> {
    config_file(spec, at).map(|(_, text)| text)
}
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn agents() -> Vec<LaunchAgent> {
    LaunchAgent::all().collect()
}

fn runner(slot: Placeholder) -> String {
    match slot {
        Placeholder::ModelBaseUrl => RUNNER_MODEL_BASE_URL.to_owned(),
        Placeholder::TokenHelper => "/opt/nessa/bin/nessa-token-helper".to_owned(),
        Placeholder::Workspace => "/workspace".to_owned(),
        Placeholder::TurnHome => "/run/nessa/turns/run-1/home".to_owned(),
        Placeholder::EgressProxy => RUNNER_EGRESS_PROXY.to_owned(),
    }
}

fn local(slot: Placeholder) -> String {
    match slot {
        Placeholder::ModelBaseUrl => "http://127.0.0.1:39001".to_owned(),
        Placeholder::TokenHelper => "/usr/local/libexec/nessa-token-helper".to_owned(),
        Placeholder::Workspace => "/home/someone/work".to_owned(),
        Placeholder::TurnHome => "/home/someone".to_owned(),
        Placeholder::EgressProxy => String::new(),
    }
}

fn whole(spec: &AgentLaunchSpec, at: &dyn Fn(Placeholder) -> String) -> BTreeMap<String, String> {
    let mut all = environment(&spec.identity_environment, at);
    all.extend(environment(&spec.runtime_environment, at));
    all
}

fn turn_token_defs() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/internal/turn-token.schema.json"
    ))
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn rewrite(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(target)) = map.get_mut("$ref") {
                if let Some(name) = target.strip_prefix("nessa:internal/turn-token/v1#/$defs/") {
                    *target = format!("#/$defs/tt_{name}");
                } else if let Some(name) = target.strip_prefix("#/$defs/") {
                    *target = format!("#/$defs/{name}");
                }
            }
            map.values_mut().for_each(rewrite);
        }
        Value::Array(items) => items.iter_mut().for_each(rewrite),
        _ => {}
    }
}

fn validator(schema_file: &str, def: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(format!(
        "{}/../../protocol/internal/{schema_file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    let mut defs = schema["$defs"].as_object().unwrap().clone();
    let tokens = turn_token_defs();
    let mut token_defs = tokens["$defs"].clone();
    rename_local(&mut token_defs);
    for (name, body) in token_defs.as_object().unwrap() {
        defs.insert(format!("tt_{name}"), body.clone());
    }
    let mut root = json!({"$ref": format!("#/$defs/{def}"), "$defs": defs});
    rewrite(&mut root);
    jsonschema::options().offline().build(&root).unwrap()
}

fn rename_local(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(target)) = map.get_mut("$ref") {
                if let Some(name) = target.strip_prefix("#/$defs/") {
                    *target = format!("nessa:internal/turn-token/v1#/$defs/{name}");
                }
            }
            map.values_mut().for_each(rename_local);
        }
        Value::Array(items) => items.iter_mut().for_each(rename_local),
        _ => {}
    }
}

fn assert_valid(validator: &jsonschema::Validator, instance: &Value) {
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{instance}\n{errors:#?}");
}

#[test]
fn every_launch_spec_matches_the_runner_schema() {
    let validator = validator("sandbox-runner.schema.json", "AgentLaunchSpec");
    for agent in agents() {
        let mut spec = serde_json::to_value(launch_spec(agent)).unwrap();
        assert_valid(&validator, &spec);
        spec["executable"] = json!("/usr/bin/agent");
        assert!(!validator.is_valid(&spec), "the schema is enforced");
    }
}

#[test]
fn the_turn_token_frames_match_their_schema() {
    let claims = TurnTokenClaims {
        deployment: "acme".into(),
        org: "org_1".into(),
        conversation: "conv-1".into(),
        turn: "turn-1".into(),
        store_incarnation: "0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0".into(),
        run_epoch: 3,
        initiator: "p_1".into(),
        origin_kind: OriginKind::Person,
        owning_group: "g_red".into(),
        payer: Payer {
            kind: PayerKind::Team,
            group: "g_red".into(),
            fallback: false,
        },
        accounts: TurnAccounts {
            organization: "org_1".into(),
            team: Some("g_red".into()),
            person: "p_1".into(),
        },
        provider: EgressProvider::Anthropic,
        workload: "spiffe://cell/d/acme/s/sbx-1".into(),
        prices: nessa_agent_launch::protocol::TurnPrices {
            digest: "ab".repeat(32),
        },
        exp: 1_700_000_000_000,
    };
    let mint = MintRequest {
        request: "r1".into(),
        conversation_id: "conv-1".into(),
        execution_id: "turn-1".into(),
        run_epoch: 3,
        epoch: 3,
        store_incarnation: "0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0".into(),
        provider: EgressProvider::Openai,
    };
    let cases: [(&str, Value); 6] = [
        ("TurnTokenClaims", serde_json::to_value(&claims).unwrap()),
        ("MintRequest", {
            let mut framed = serde_json::to_value(&mint).unwrap();
            framed["type"] = json!("turnToken.mint");
            framed
        }),
        (
            "MintAnswer",
            serde_json::to_value(MintAnswer::Issued {
                request: "r1".into(),
                token: "nt1.a.b".into(),
                expires_at_ms: 9,
            })
            .unwrap(),
        ),
        (
            "MintAnswer",
            serde_json::to_value(MintAnswer::Refused {
                request: "r1".into(),
                reason: MintRefusal::IncarnationMismatch,
            })
            .unwrap(),
        ),
        (
            "HelperAnswer",
            serde_json::to_value(HelperAnswer::Token {
                v: 1,
                token: "nt1.a.b".into(),
                expires_at_ms: 9,
            })
            .unwrap(),
        ),
        (
            "HelperAnswer",
            serde_json::to_value(HelperAnswer::Refused {
                v: 1,
                refused: HelperRefusal::NoLiveTurn,
            })
            .unwrap(),
        ),
    ];
    let schema = turn_token_defs();
    for (def, instance) in cases {
        let root = json!({"$ref": format!("#/$defs/{def}"), "$defs": schema["$defs"].clone()});
        let validator = jsonschema::options().offline().build(&root).unwrap();
        assert_valid(&validator, &instance);
    }
    let back: TurnTokenClaims =
        serde_json::from_value(serde_json::to_value(&claims).unwrap()).unwrap();
    assert_eq!(back, claims);
}

#[test]
fn a_spec_takes_nothing_about_the_turn_so_every_initiator_gets_the_same_fingerprint() {
    for agent in agents() {
        let first = launch_spec(agent);
        let second = launch_spec(agent);
        assert_eq!(first, second);
        assert_eq!(first.fingerprint, fingerprint(&first));
        assert_eq!(first.fingerprint.len(), 64);
        let changed = AgentLaunchSpec {
            version: "0.0.0".into(),
            ..first.clone()
        };
        assert_ne!(fingerprint(&changed), first.fingerprint);
    }
    assert_ne!(
        launch_spec(LaunchAgent::named("claude").unwrap()).fingerprint,
        launch_spec(LaunchAgent::named("codex").unwrap()).fingerprint
    );
}

#[test]
fn no_removed_credential_is_ever_set_by_either_launcher() {
    for agent in agents() {
        let spec = launch_spec(agent);
        assert!(!spec.removed_credentials.is_empty());
        for at in [&runner as &dyn Fn(Placeholder) -> String, &local] {
            let env = whole(&spec, at);
            for removed in &spec.removed_credentials {
                assert!(!env.contains_key(removed), "{agent:?} sets {removed}");
            }
        }
    }
}

#[test]
fn the_runner_sends_every_request_through_its_egress_proxy() {
    for agent in agents() {
        let env = whole(&launch_spec(agent), &runner);
        for name in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            assert_eq!(env[name], RUNNER_EGRESS_PROXY, "{agent:?} {name}");
        }
        for name in ["NO_PROXY", "no_proxy"] {
            assert_eq!(env[name], RUNNER_NO_PROXY, "{agent:?} {name}");
        }
        assert_eq!(env["GIT_CONFIG_COUNT"], "1");
        assert_eq!(env["GIT_CONFIG_KEY_0"], "http.proxy");
        assert_eq!(env["GIT_CONFIG_VALUE_0"], RUNNER_EGRESS_PROXY);
    }
}

#[test]
fn the_local_launcher_sets_no_proxy_and_no_half_git_config() {
    for agent in agents() {
        let env = whole(&launch_spec(agent), &local);
        for name in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_VALUE_0",
        ] {
            assert!(!env.contains_key(name), "{agent:?} sets {name}");
        }
        assert_eq!(env["NO_PROXY"], RUNNER_NO_PROXY);
        assert_eq!(env["no_proxy"], RUNNER_NO_PROXY);
    }
}

#[test]
fn claude_reaches_the_model_through_the_base_url_and_the_helper() {
    let spec = launch_spec(LaunchAgent::named("claude").unwrap());
    assert!(spec.arguments.is_empty());
    assert_eq!(spec.provider, EgressProvider::Anthropic);
    let env = whole(&spec, &runner);
    assert_eq!(env["ANTHROPIC_BASE_URL"], "http://127.0.0.1:7480/anthropic");
    assert_eq!(env["CLAUDE_CONFIG_DIR"], "/var/lib/nessa/agents/claude");
    assert_eq!(
        env["CLAUDE_CODE_API_KEY_HELPER_TTL_MS"],
        HELPER_TTL_MS.to_string()
    );
    for name in ["DISABLE_TELEMETRY", "DISABLE_ERROR_REPORTING"] {
        assert_eq!(env[name], "1");
    }
    let SessionSettings::Claude { api_key_helper } = &spec.session else {
        panic!("a Claude spec has Claude session settings");
    };
    assert_eq!(
        env["NESSA_TOKEN_HELPER"],
        "/opt/nessa/bin/nessa-token-helper"
    );
    assert_eq!(
        fixed_text(api_key_helper).as_deref(),
        Some("\"$NESSA_TOKEN_HELPER\" anthropic")
    );
    assert_eq!(spec.copy_out, ["projects/**/*.jsonl"]);
}

#[test]
fn codex_gets_one_provider_entry_with_a_helper_command_in_its_config_file() {
    let spec = launch_spec(LaunchAgent::named("codex").unwrap());
    assert_eq!(spec.provider, EgressProvider::Openai);
    let SessionSettings::Codex {
        codex_delivery,
        auth_args,
        refresh_interval_ms,
        ..
    } = &spec.session
    else {
        panic!("a Codex spec has Codex session settings");
    };
    assert_eq!(*codex_delivery, CODEX_DELIVERY);
    assert_eq!(*codex_delivery, CodexDelivery::ConfigFile);
    assert!(spec.arguments.is_empty());
    let env = whole(&spec, &runner);
    assert_eq!(env["CODEX_HOME"], "/var/lib/nessa/agents/codex");
    assert!(!env.contains_key("CODEX_CONFIG"));
    let config: toml::Value = codex_config_file(&spec, &runner).unwrap().parse().unwrap();
    let expected: toml::Value = toml::toml! {
        model_provider = "nessa"
        web_search = "disabled"
        [model_providers.nessa]
        name = "nessa"
        base_url = "http://127.0.0.1:7480/openai/v1"
        wire_api = "responses"
        requires_openai_auth = false
        [model_providers.nessa.auth]
        command = "/opt/nessa/bin/nessa-token-helper"
        args = ["openai"]
        refresh_interval_ms = 5000
    }
    .into();
    assert_eq!(config, expected);
    assert_eq!(auth_args, &["openai"]);
    assert_eq!(*refresh_interval_ms, HELPER_TTL_MS);
    assert_eq!(spec.copy_out, ["sessions/**/*.jsonl"]);
    assert_eq!(
        codex_config_file(&launch_spec(LaunchAgent::named("claude").unwrap()), &runner),
        None
    );
}

#[test]
fn a_helper_path_with_quotes_or_backslashes_stays_one_toml_string() {
    let awkward = |slot: Placeholder| match slot {
        Placeholder::TokenHelper => r#"C:\Program Files\Nessa "helper".exe"#.to_owned(),
        other => local(other),
    };
    let config: toml::Value =
        codex_config_file(&launch_spec(LaunchAgent::named("codex").unwrap()), &awkward)
            .unwrap()
            .parse()
            .unwrap();
    assert_eq!(
        config["model_providers"]["nessa"]["auth"]["command"].as_str(),
        Some(r#"C:\Program Files\Nessa "helper".exe"#)
    );
}

#[test]
fn a_value_that_resolves_empty_is_not_set() {
    let env = environment(
        &BTreeMap::from([
            (
                "ONLY_PROXY".to_owned(),
                nessa_agent_launch::spec::LaunchValue(vec![
                    nessa_agent_launch::spec::LaunchPart::Placeholder(Placeholder::EgressProxy),
                ]),
            ),
            (
                "KEPT".to_owned(),
                nessa_agent_launch::spec::LaunchValue(vec![
                    nessa_agent_launch::spec::LaunchPart::Literal("x".into()),
                ]),
            ),
        ]),
        &local,
    );
    assert_eq!(env, BTreeMap::from([("KEPT".to_owned(), "x".to_owned())]));
}

fn harness_pin(harness: &str, package: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../nessa-sdk/harnesses")
        .join(harness)
        .join("package.json");
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    manifest["dependencies"][package]
        .as_str()
        .unwrap_or_else(|| panic!("{} pins {package}", path.display()))
        .to_owned()
}

#[test]
fn the_spec_names_the_versions_the_harnesses_install() {
    assert_eq!(
        harness_pin("claude-acp", "@agentclientprotocol/claude-agent-acp"),
        CLAUDE_ACP_VERSION
    );
    assert_eq!(
        harness_pin("codex-acp", "@agentclientprotocol/codex-acp"),
        CODEX_ACP_VERSION
    );
    for agent in agents() {
        let spec = launch_spec(agent);
        let pinned = match agent.agent().name() {
            "claude" => CLAUDE_ACP_VERSION,
            "codex" => CODEX_ACP_VERSION,
            other => panic!("no pin for {other}"),
        };
        assert_eq!(spec.version, pinned);
    }
}

#[test]
fn the_helper_is_asked_again_at_half_the_default_lease() {
    assert_eq!(
        u128::from(HELPER_TTL_MS) * 2,
        nessa_deployment::application::DEFAULT_LEASE_TTL.as_millis()
    );
}

#[test]
fn the_process_keeps_what_it_inherits_except_the_removed_credentials() {
    for agent in agents() {
        let spec = launch_spec(agent);
        let mut inherited: Vec<(String, String)> = spec
            .removed_credentials
            .iter()
            .map(|name| (name.clone(), "leaked".to_owned()))
            .collect();
        inherited.push(("PATH".to_owned(), "/usr/bin".to_owned()));
        inherited.push((
            spec.native_home.variable.clone(),
            "/home/someone/.own".to_owned(),
        ));
        let whole = process_environment(&spec, inherited, "/srv/ns/agents/home", &local);
        for name in &spec.removed_credentials {
            assert!(!whole.contains_key(name), "{agent:?} {name}");
        }
        assert_eq!(whole["PATH"], "/usr/bin");
        assert_eq!(whole[&spec.native_home.variable], "/srv/ns/agents/home");
        for (name, value) in environment(&spec.identity_environment, &local) {
            if name != spec.native_home.variable {
                assert_eq!(whole[&name], value);
            }
        }
    }
}

#[test]
fn each_sandbox_launch_is_served_by_the_egress_its_descriptor_names() {
    for agent in nessa_types::agents::AgentId::ALL {
        let named = agent.descriptor().launch.sandbox_egress;
        let launched = LaunchAgent::named(agent.name())
            .map(|launch| serde_json::to_value(launch.provider()).unwrap());
        assert_eq!(launched, named.map(Value::from), "{}", agent.name());
    }
}
