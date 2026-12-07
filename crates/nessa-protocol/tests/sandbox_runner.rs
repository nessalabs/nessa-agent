use std::collections::{BTreeMap, BTreeSet};

use nessa_agent_launch::{
    protocol::{MintAnswer, MintRefusal, MintRequest},
    spec::{
        AgentLaunchSpec, EgressProvider, LaunchAgent, LaunchPart, LaunchValue, NativeHome,
        Placeholder, SessionSettings,
    },
};
use nessa_protocol::{
    lease::CommandEnd,
    sandbox_runner::{
        fingerprint, read_bootstrap_claims_unverified, Account, Accounted, Ack, Activity, Adopt,
        Adopted, BootstrapClaims, Cleanup, Data, Draining, EgressConnection, EgressHost,
        EgressPolicy, Exited, FrameError, GitCredentialAnswer, GitCredentialMint,
        GitCredentialRefusal, Hello, HelloRun, Input, InputClosed, Keepalive, Killed, Launch,
        LaunchRefusal, LaunchRefused, LeaderFrame, McpOpened, Output, OutputClosed, Refused,
        RefusedReason, RunBound, RunKind, RunnerFrame, RunnerToken, RunnerTokenError,
        RunnerTokenKind, Secret, SessionClaims, Snapshot, SnapshotFailed, SnapshotFailure,
        SnapshotUpload, Snapshotted, StartTask, Started, Stop, TaskEnded, MAX_DATA_BYTES,
        MAX_FRAME_BYTES, SCHEMA, SCHEMA_ID,
    },
};
use serde_json::{json, Value};

const TURN_TOKEN: &str = include_str!("../../../protocol/internal/turn-token.schema.json");
const TURN_TOKEN_ID: &str = "nessa:internal/turn-token/v1";
const RUN: &str = "6f1c0a52-2d3e-4f4a-9b5c-6d7e8f9a0b1c";
const STORE: &str = "5a5a5a5a-0000-4000-8000-000000000000";
const SANDBOX: &str = "sbx-0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

fn value(parts: &[LaunchPart]) -> LaunchValue {
    LaunchValue(parts.to_vec())
}

fn claude_launch() -> AgentLaunchSpec {
    AgentLaunchSpec {
        agent: LaunchAgent::named("claude").unwrap(),
        version: "0.76.0".to_owned(),
        executable: "/opt/nessa/agents/claude/bin/claude-code-acp".to_owned(),
        arguments: Vec::new(),
        provider: EgressProvider::Anthropic,
        identity_environment: BTreeMap::from([
            (
                "ANTHROPIC_BASE_URL".to_owned(),
                value(&[
                    LaunchPart::Placeholder(Placeholder::ModelBaseUrl),
                    LaunchPart::Literal("/anthropic".to_owned()),
                ]),
            ),
            (
                "CLAUDE_CONFIG_DIR".to_owned(),
                value(&[LaunchPart::Literal(
                    "/var/lib/nessa/agents/claude".to_owned(),
                )]),
            ),
        ]),
        runtime_environment: BTreeMap::from([
            (
                "HTTPS_PROXY".to_owned(),
                value(&[LaunchPart::Placeholder(Placeholder::EgressProxy)]),
            ),
            (
                "DISABLE_TELEMETRY".to_owned(),
                value(&[LaunchPart::Literal("1".to_owned())]),
            ),
        ]),
        removed_credentials: vec![
            "ANTHROPIC_API_KEY".to_owned(),
            "CLAUDE_CODE_OAUTH_TOKEN".to_owned(),
        ],
        session: SessionSettings::Claude {
            api_key_helper: value(&[
                LaunchPart::Placeholder(Placeholder::TokenHelper),
                LaunchPart::Literal(" anthropic".to_owned()),
            ]),
        },
        native_home: NativeHome {
            variable: "CLAUDE_CONFIG_DIR".to_owned(),
            path: "/var/lib/nessa/agents/claude".to_owned(),
        },
        copy_out: vec!["projects/**/*.jsonl".to_owned()],
        fingerprint: "ab".repeat(32),
    }
}

fn codex_launch() -> AgentLaunchSpec {
    AgentLaunchSpec {
        agent: LaunchAgent::named("codex").unwrap(),
        version: "1.12.0".to_owned(),
        executable: "/opt/nessa/agents/codex/bin/codex-acp".to_owned(),
        provider: EgressProvider::Openai,
        identity_environment: BTreeMap::from([(
            "CODEX_HOME".to_owned(),
            value(&[LaunchPart::Literal(
                "/var/lib/nessa/agents/codex".to_owned(),
            )]),
        )]),
        removed_credentials: vec!["OPENAI_API_KEY".to_owned(), "CODEX_API_KEY".to_owned()],
        session: SessionSettings::Codex {
            codex_delivery: nessa_agent_launch::vendors::CodexDelivery::ConfigFile,
            base_url: value(&[
                LaunchPart::Placeholder(Placeholder::ModelBaseUrl),
                LaunchPart::Literal("/openai/v1".to_owned()),
            ]),
            auth_command: value(&[LaunchPart::Placeholder(Placeholder::TokenHelper)]),
            auth_args: vec!["openai".to_owned()],
            refresh_interval_ms: 60_000,
        },
        native_home: NativeHome {
            variable: "CODEX_HOME".to_owned(),
            path: "/var/lib/nessa/agents/codex".to_owned(),
        },
        copy_out: vec!["sessions/**/*.jsonl".to_owned()],
        ..claude_launch()
    }
}

fn cleanup() -> Cleanup {
    Cleanup {
        confirmed: true,
        forced: false,
    }
}

fn policy() -> EgressPolicy {
    EgressPolicy {
        revision: 3,
        hosts: vec![
            EgressHost {
                host: "registry.npmjs.org".to_owned(),
                port: 443,
            },
            EgressHost {
                host: "*.githubusercontent.com".to_owned(),
                port: 443,
            },
        ],
        git_hosts: vec!["github.com".to_owned()],
    }
}

fn runner_frames() -> Vec<RunnerFrame> {
    vec![
        RunnerFrame::Hello(Hello {
            protocol: fingerprint(),
            build: "0.2.2".to_owned(),
            sandbox: SANDBOX.to_owned(),
            store_incarnation: STORE.to_owned(),
            generation: 4,
            instance: "a5".repeat(16),
            credential: Secret("nsb1.claims.signature".to_owned()),
            adopted: None,
            runs: Vec::new(),
            timings: nessa_protocol::sandbox_runner::HelloTimings::default(),
        }),
        RunnerFrame::Hello(Hello {
            protocol: fingerprint(),
            build: "0.2.2".to_owned(),
            sandbox: SANDBOX.to_owned(),
            store_incarnation: STORE.to_owned(),
            generation: 4,
            instance: "a5".repeat(16),
            credential: Secret("nss1.claims.signature".to_owned()),
            adopted: Some(2),
            runs: vec![HelloRun {
                run: RUN.to_owned(),
                cmd_epoch: 2,
                kind: RunKind::Turn,
            }],
            timings: nessa_protocol::sandbox_runner::HelloTimings {
                setup_ms: 1200,
                restore_ms: 900,
                dial_ms: 40,
            },
        }),
        RunnerFrame::Adopted(Adopted {
            epoch: 3,
            killed: vec![Killed {
                run: RUN.to_owned(),
                cmd_epoch: 2,
                cleanup: cleanup(),
            }],
        }),
        RunnerFrame::Started(Started {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            uid: 20_017,
        }),
        RunnerFrame::LaunchRefused(LaunchRefused {
            run: RUN.to_owned(),
            cmd_epoch: 2,
            reason: LaunchRefusal::StaleEpoch,
        }),
        RunnerFrame::Output(Output {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "acp".to_owned(),
            seq: 0,
            data: Data(br#"{"jsonrpc":"2.0"}"#.to_vec()),
        }),
        RunnerFrame::OutputClosed(OutputClosed {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "mcp:1".to_owned(),
        }),
        RunnerFrame::Ack(Ack {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "acp".to_owned(),
            seq: 9,
        }),
        RunnerFrame::McpOpened(McpOpened {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "mcp:1".to_owned(),
            server: "nessa".to_owned(),
        }),
        RunnerFrame::EgressConnection(EgressConnection {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            host: "evil.example".to_owned(),
            port: 443,
            allowed: false,
            policy_revision: 3,
            bytes_up: 0,
            bytes_down: 0,
        }),
        RunnerFrame::GitCredentialMint(GitCredentialMint {
            request: "git-1".to_owned(),
            run: None,
            cmd_epoch: 3,
            conversation: "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5".to_owned(),
            host: "github.com".to_owned(),
        }),
        RunnerFrame::TurnTokenMint(MintRequest {
            request: "mint-1".to_owned(),
            conversation_id: "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5".to_owned(),
            execution_id: "exec-1".to_owned(),
            run_epoch: 3,
            epoch: 3,
            store_incarnation: STORE.to_owned(),
            provider: EgressProvider::Anthropic,
        }),
        RunnerFrame::Exited(Exited {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            cleanup: cleanup(),
            workspace_changed: true,
        }),
        RunnerFrame::Accounted(Accounted {
            run: RUN.to_owned(),
            held: false,
            cleanup: None,
        }),
        RunnerFrame::Accounted(Accounted {
            run: RUN.to_owned(),
            held: false,
            cleanup: Some(Cleanup {
                confirmed: false,
                forced: true,
            }),
        }),
        RunnerFrame::Snapshotted(Snapshotted {
            request: "snap-1".to_owned(),
            cmd_epoch: 3,
            bytes: 1_024,
            sha256: "cd".repeat(32),
            head: Some("0123abcd".to_owned()),
        }),
        RunnerFrame::Snapshotted(Snapshotted {
            request: "snap-2".to_owned(),
            cmd_epoch: 3,
            bytes: 0,
            sha256: "cd".repeat(32),
            head: None,
        }),
        RunnerFrame::SnapshotFailed(SnapshotFailed {
            request: "snap-3".to_owned(),
            cmd_epoch: 3,
            reason: SnapshotFailure::TooLarge,
        }),
        RunnerFrame::TaskEnded(TaskEnded {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            end: CommandEnd::Exited { code: 0 },
            stdout: Data(b"ok".to_vec()),
            stderr: Data(Vec::new()),
            cleanup: cleanup(),
        }),
        RunnerFrame::TaskEnded(TaskEnded {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            end: CommandEnd::TimedOut,
            stdout: Data(Vec::new()),
            stderr: Data(Vec::new()),
            cleanup: cleanup(),
        }),
        RunnerFrame::Activity(Activity {
            runs: 1,
            tasks: 0,
            disk_bytes: 4_096,
        }),
        RunnerFrame::Draining(Draining {}),
        RunnerFrame::Keepalive(Keepalive {}),
    ]
}

fn leader_frames() -> Vec<LeaderFrame> {
    vec![
        LeaderFrame::Adopt(Adopt {
            epoch: 3,
            store_incarnation: STORE.to_owned(),
            session: Secret("nss1.claims.signature".to_owned()),
            proxy: "https://egress.acme.example".to_owned(),
            workload_certificate: nessa_protocol::sandbox_runner::WorkloadCertificatePem {
                cert_pem: "-----BEGIN CERTIFICATE-----".to_owned(),
                key_pem: Secret("-----BEGIN PRIVATE KEY-----".to_owned()),
                chain_pem: "-----BEGIN CERTIFICATE-----".to_owned(),
                subject: format!("{SANDBOX}-5a5a5a5a-g4.sandboxes.acme.nessa.internal"),
                expires_at_ms: 1_800_000_000_000,
            },
            egress_policy: policy(),
            idle_report_ms: 15_000,
        }),
        LeaderFrame::Refused(Refused {
            reason: RefusedReason::ForeignIncarnation,
        }),
        LeaderFrame::EgressPolicy(policy()),
        LeaderFrame::Launch(Box::new(Launch {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            conversation: "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5".to_owned(),
            agent: claude_launch(),
            binding: BTreeMap::from([("NESSA_MODEL".to_owned(), "sonnet".to_owned())]),
        })),
        LeaderFrame::Launch(Box::new(Launch {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            conversation: "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5".to_owned(),
            agent: codex_launch(),
            binding: BTreeMap::new(),
        })),
        LeaderFrame::RunBound(RunBound {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            execution_id: "exec-1".to_owned(),
        }),
        LeaderFrame::Input(Input {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "acp".to_owned(),
            seq: 0,
            data: Data(b"{}".to_vec()),
        }),
        LeaderFrame::InputClosed(InputClosed {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "acp".to_owned(),
        }),
        LeaderFrame::Ack(Ack {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            channel: "acp".to_owned(),
            seq: 0,
        }),
        LeaderFrame::Stop(Stop {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            grace_ms: 5_000,
            kill_ms: 5_000,
        }),
        LeaderFrame::Account(Account {
            run: RUN.to_owned(),
        }),
        LeaderFrame::Snapshot(Snapshot {
            request: "snap-1".to_owned(),
            cmd_epoch: 3,
            upload: None,
        }),
        LeaderFrame::Snapshot(Snapshot {
            request: "snap-2".to_owned(),
            cmd_epoch: 3,
            upload: Some(SnapshotUpload {
                url: Secret("https://blob.example/upload?sig=abc".to_owned()),
                expires_at_ms: 1_800_000_000_000,
                max_bytes: 1 << 30,
            }),
        }),
        LeaderFrame::StartTask(StartTask {
            run: RUN.to_owned(),
            cmd_epoch: 3,
            argv: vec!["npm".to_owned(), "test".to_owned()],
            cwd: "/workspace".to_owned(),
            timeout_ms: 7_200_000,
        }),
        LeaderFrame::GitCredential(GitCredentialAnswer::Issued {
            request: "git-1".to_owned(),
            username: "x-access-token".to_owned(),
            password: Secret("ghs_secret".to_owned()),
            expires_at_ms: 1_800_000_000_000,
        }),
        LeaderFrame::GitCredential(GitCredentialAnswer::Refused {
            request: "git-2".to_owned(),
            reason: GitCredentialRefusal::NoProfileConnector,
        }),
        LeaderFrame::TurnToken(MintAnswer::Issued {
            request: "mint-1".to_owned(),
            token: "nt1.claims.signature".to_owned(),
            expires_at_ms: 1_800_000_000_000,
        }),
        LeaderFrame::TurnToken(MintAnswer::Refused {
            request: "mint-2".to_owned(),
            reason: MintRefusal::EpochMismatch,
        }),
        LeaderFrame::Keepalive(Keepalive {}),
    ]
}

fn schema_def(kind: &str) -> String {
    match kind {
        "turnToken.mint" => format!("{TURN_TOKEN_ID}#/$defs/MintRequest"),
        "turnToken.issued" | "turnToken.refused" => format!("{TURN_TOKEN_ID}#/$defs/MintAnswer"),
        "gitCredential.issued" | "gitCredential.refused" => {
            format!("{SCHEMA_ID}#/$defs/GitCredentialAnswer")
        }
        "gitCredential.mint" => format!("{SCHEMA_ID}#/$defs/GitCredentialMint"),
        other => {
            let mut chars = other.chars();
            let first = chars.next().unwrap().to_ascii_uppercase();
            format!("{SCHEMA_ID}#/$defs/{first}{}", chars.as_str())
        }
    }
}

fn schema_errors(kind: &str, encoded: &Value) -> Vec<String> {
    let runner: Value = serde_json::from_str(SCHEMA).unwrap();
    let token: Value = serde_json::from_str(TURN_TOKEN).unwrap();
    let registry = jsonschema::Registry::new()
        .add(SCHEMA_ID, jsonschema::Resource::from_contents(runner))
        .unwrap()
        .add(TURN_TOKEN_ID, jsonschema::Resource::from_contents(token))
        .unwrap()
        .prepare()
        .unwrap();
    let validator = jsonschema::options()
        .with_registry(&registry)
        .build(&json!({ "$ref": schema_def(kind) }))
        .unwrap();
    validator
        .iter_errors(encoded)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect()
}

fn check(kind: &str, encoded: &Value) {
    let errors = schema_errors(kind, encoded);
    assert!(
        errors.is_empty(),
        "{kind} breaks the schema: {errors:?}\n{encoded}"
    );
}

#[test]
fn the_schema_check_refuses_a_broken_frame() {
    let mut hello = serde_json::to_value(&runner_frames()[0]).unwrap();
    hello.as_object_mut().unwrap().remove("storeIncarnation");
    assert!(!schema_errors("hello", &hello).is_empty());
    let mut mint = serde_json::to_value(&runner_frames()[11]).unwrap();
    assert_eq!(mint["type"], "turnToken.mint");
    mint["provider"] = json!("gemini");
    assert!(!schema_errors("turnToken.mint", &mint).is_empty());
    let mut adopt = serde_json::to_value(&leader_frames()[0]).unwrap();
    adopt["egressPolicy"]
        .as_object_mut()
        .unwrap()
        .remove("type");
    assert!(!schema_errors("adopt", &adopt).is_empty());
    assert!(matches!(
        LeaderFrame::decode(&serde_json::to_vec(&adopt).unwrap()),
        Err(FrameError::Malformed(_))
    ));
}

fn schema_frame_types() -> BTreeSet<String> {
    let runner: Value = serde_json::from_str(SCHEMA).unwrap();
    let mut types = BTreeSet::new();
    let mut collect = |definition: &Value| {
        if let Some(kind) = definition
            .pointer("/properties/type/const")
            .and_then(Value::as_str)
        {
            types.insert(kind.to_owned());
        }
    };
    for definition in runner["$defs"].as_object().unwrap().values() {
        collect(definition);
        for branch in definition["oneOf"].as_array().into_iter().flatten() {
            collect(branch);
        }
    }
    for kind in ["turnToken.mint", "turnToken.issued", "turnToken.refused"] {
        types.insert(kind.to_owned());
    }
    types
}

#[test]
fn every_frame_round_trips_through_the_schema() {
    let mut seen = BTreeSet::new();
    for frame in runner_frames() {
        let bytes = frame.encode().unwrap();
        let encoded: Value = serde_json::from_slice(&bytes).unwrap();
        let kind = encoded["type"].as_str().unwrap().to_owned();
        check(&kind, &encoded);
        assert_eq!(RunnerFrame::decode(&bytes).unwrap(), frame, "{kind}");
        seen.insert(kind);
    }
    for frame in leader_frames() {
        let bytes = frame.encode().unwrap();
        let encoded: Value = serde_json::from_slice(&bytes).unwrap();
        let kind = encoded["type"].as_str().unwrap().to_owned();
        check(&kind, &encoded);
        assert_eq!(LeaderFrame::decode(&bytes).unwrap(), frame, "{kind}");
        seen.insert(kind);
    }
    let rust: BTreeSet<String> = RunnerFrame::TYPES
        .iter()
        .chain(LeaderFrame::TYPES)
        .map(|kind| (*kind).to_owned())
        .collect();
    let schema = schema_frame_types();
    assert_eq!(
        rust, schema,
        "every schema frame has a Rust frame, and no more"
    );
    assert_eq!(seen, rust, "every Rust frame type has a sample");
}

#[test]
fn a_frame_with_an_unknown_field_or_type_is_refused() {
    for frame in runner_frames() {
        let mut value = serde_json::to_value(&frame).unwrap();
        value["extra"] = json!(true);
        assert!(
            matches!(
                RunnerFrame::decode(&serde_json::to_vec(&value).unwrap()),
                Err(FrameError::Malformed(_))
            ),
            "{} took an unknown field",
            value["type"]
        );
    }
    for frame in leader_frames() {
        let mut value = serde_json::to_value(&frame).unwrap();
        value["extra"] = json!(true);
        assert!(
            matches!(
                LeaderFrame::decode(&serde_json::to_vec(&value).unwrap()),
                Err(FrameError::Malformed(_))
            ),
            "{} took an unknown field",
            value["type"]
        );
    }
    let mut output = serde_json::to_value(&runner_frames()[5]).unwrap();
    assert_eq!(output["type"], "output");
    output["data"] = json!("not base64!");
    assert!(RunnerFrame::decode(&serde_json::to_vec(&output).unwrap()).is_err());
    assert!(matches!(
        RunnerFrame::decode(br#"{"type":"adopt"}"#),
        Err(FrameError::UnknownType(kind)) if kind == "adopt"
    ));
    assert!(matches!(
        LeaderFrame::decode(br#"{"type":"hello"}"#),
        Err(FrameError::UnknownType(kind)) if kind == "hello"
    ));
    assert!(matches!(
        LeaderFrame::decode(br#"{"run":"x"}"#),
        Err(FrameError::UnknownType(kind)) if kind.is_empty()
    ));
    let huge = vec![b' '; MAX_FRAME_BYTES + 1];
    assert!(matches!(
        RunnerFrame::decode(&huge),
        Err(FrameError::TooLarge { .. })
    ));
}

const SECRET_FIELDS: &[&str] = &[
    "credential",
    "session",
    "keyPem",
    "password",
    "url",
    "token",
];

fn secret_values(value: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                match inner {
                    Value::String(text) if SECRET_FIELDS.contains(&key.as_str()) => {
                        found.push((key.clone(), text.clone()))
                    }
                    other => secret_values(other, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| secret_values(item, found)),
        _ => {}
    }
}

#[test]
fn secrets_never_show_in_debug_output() {
    let mut found = Vec::new();
    let mut shown = Vec::new();
    for frame in runner_frames() {
        secret_values(&serde_json::to_value(&frame).unwrap(), &mut found);
        shown.push(format!("{frame:?}"));
    }
    for frame in leader_frames() {
        secret_values(&serde_json::to_value(&frame).unwrap(), &mut found);
        shown.push(format!("{frame:?}"));
    }
    let named: BTreeSet<&str> = found.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        named,
        SECRET_FIELDS.iter().copied().collect::<BTreeSet<_>>(),
        "every secret field has a sample"
    );
    let shown = shown.join("\n");
    for (key, secret) in found {
        assert!(!shown.contains(&secret), "{key} leaked: {secret}");
    }
}

fn required_keys(kind: &str) -> Vec<String> {
    let reference = schema_def(kind);
    let (id, pointer) = reference.split_once('#').unwrap();
    let schema: Value =
        serde_json::from_str(if id == SCHEMA_ID { SCHEMA } else { TURN_TOKEN }).unwrap();
    let definition = schema.pointer(pointer).unwrap();
    let branch = definition["oneOf"]
        .as_array()
        .and_then(|branches| {
            branches
                .iter()
                .find(|branch| branch.pointer("/properties/type/const") == Some(&json!(kind)))
        })
        .unwrap_or(definition);
    branch["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap().to_owned())
        .filter(|key| key != "type")
        .collect()
}

#[test]
fn a_frame_missing_any_field_the_schema_requires_is_refused() {
    let mut checked = 0;
    let encoded: Vec<(bool, Value)> = runner_frames()
        .iter()
        .map(|frame| (true, serde_json::to_value(frame).unwrap()))
        .chain(
            leader_frames()
                .iter()
                .map(|frame| (false, serde_json::to_value(frame).unwrap())),
        )
        .collect();
    for (from_runner, value) in encoded {
        let kind = value["type"].as_str().unwrap().to_owned();
        for key in required_keys(&kind) {
            let mut broken = value.clone();
            assert!(
                broken.as_object_mut().unwrap().remove(&key).is_some(),
                "{kind}.{key}"
            );
            assert!(!schema_errors(&kind, &broken).is_empty());
            let bytes = serde_json::to_vec(&broken).unwrap();
            let refused = if from_runner {
                RunnerFrame::decode(&bytes).is_err()
            } else {
                LeaderFrame::decode(&bytes).is_err()
            };
            assert!(refused, "{kind} without {key} decoded");
            checked += 1;
        }
    }
    assert!(checked > 100);
}

#[test]
fn the_fingerprint_reads_the_canonical_schema() {
    let first = fingerprint();
    assert_eq!(first.len(), 64);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(first, fingerprint());
    assert!(RefusedReason::Superseded.is_final());
    assert!(!RefusedReason::NotLeading.is_final());
}

fn schema_data_fields() -> BTreeSet<(String, String)> {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let mut found = BTreeSet::new();
    for (def, body) in schema["$defs"].as_object().unwrap() {
        let Some(properties) = body["properties"].as_object() else {
            continue;
        };
        for (key, property) in properties {
            if property["$ref"] == json!("#/$defs/Data") {
                found.insert((def.clone(), key.clone()));
            }
        }
    }
    found
}

type SizedFrame = ((String, String), Result<Vec<u8>, FrameError>);

fn sized_data_frames(length: usize) -> Vec<SizedFrame> {
    let bytes = || Data(vec![0xa5; length]);
    let small = || Data(Vec::new());
    let mut sized = Vec::new();
    for frame in runner_frames() {
        match frame {
            RunnerFrame::Output(mut output) => {
                output.data = bytes();
                sized.push((("Output", "data"), RunnerFrame::Output(output).encode()));
            }
            RunnerFrame::TaskEnded(ended) => {
                let mut out = ended.clone();
                out.stdout = bytes();
                out.stderr = small();
                sized.push((
                    ("TaskEnded", "stdout"),
                    RunnerFrame::TaskEnded(out).encode(),
                ));
                let mut err = ended;
                err.stdout = small();
                err.stderr = bytes();
                sized.push((
                    ("TaskEnded", "stderr"),
                    RunnerFrame::TaskEnded(err).encode(),
                ));
            }
            _ => {}
        }
    }
    for frame in leader_frames() {
        if let LeaderFrame::Input(mut input) = frame {
            input.data = bytes();
            sized.push((("Input", "data"), LeaderFrame::Input(input).encode()));
        }
    }
    sized
        .into_iter()
        .map(|((def, key), encoded)| ((def.to_owned(), key.to_owned()), encoded))
        .collect()
}

#[test]
fn every_data_field_encodes_only_what_its_decoder_accepts() {
    let at_limit = sized_data_frames(MAX_DATA_BYTES);
    let fields: BTreeSet<_> = at_limit.iter().map(|(field, _)| field.clone()).collect();
    assert_eq!(fields, schema_data_fields());
    for (field, encoded) in at_limit {
        let bytes = encoded.unwrap_or_else(|error| panic!("{field:?} at the limit: {error}"));
        let decoded = RunnerFrame::decode(&bytes)
            .map(|_| ())
            .or_else(|_| LeaderFrame::decode(&bytes).map(|_| ()));
        assert!(decoded.is_ok(), "{field:?} at the limit did not decode");
    }
    for (field, encoded) in sized_data_frames(MAX_DATA_BYTES + 1) {
        assert!(
            matches!(encoded, Err(FrameError::Malformed(_))),
            "{field:?} over the limit encoded"
        );
    }
}

fn bootstrap_claims() -> BootstrapClaims {
    BootstrapClaims {
        deployment: "d-1".to_owned(),
        cell: "cell-1".to_owned(),
        sandbox: "sbx-00000000-0000-4000-8000-000000000001".to_owned(),
        store_incarnation: "0f1e2d3c-4b5a-4968-8776-655443322110".to_owned(),
        generation: 3,
        exp: 1_800_000_000_000,
    }
}

fn session_claims() -> SessionClaims {
    SessionClaims {
        deployment: "d-1".to_owned(),
        sandbox: "sbx-00000000-0000-4000-8000-000000000001".to_owned(),
        store_incarnation: "0f1e2d3c-4b5a-4968-8776-655443322110".to_owned(),
        generation: 3,
        instance: "00112233445566778899aabbccddeeff".to_owned(),
        exp: 1_800_000_000_000,
    }
}

fn token_errors(def: &str, value: &Value) -> Vec<String> {
    let runner: Value = serde_json::from_str(SCHEMA).unwrap();
    let token: Value = serde_json::from_str(TURN_TOKEN).unwrap();
    let registry = jsonschema::Registry::new()
        .add(SCHEMA_ID, jsonschema::Resource::from_contents(runner))
        .unwrap()
        .add(TURN_TOKEN_ID, jsonschema::Resource::from_contents(token))
        .unwrap()
        .prepare()
        .unwrap();
    let validator = jsonschema::options()
        .with_registry(&registry)
        .build(&json!({ "$ref": format!("{SCHEMA_ID}#/$defs/{def}") }))
        .unwrap();
    validator
        .iter_errors(value)
        .map(|e| e.to_string())
        .collect()
}

#[test]
fn runner_token_claims_match_the_schema_and_refuse_what_it_refuses() {
    let cases = [
        (
            "BootstrapClaims",
            serde_json::to_value(bootstrap_claims()).unwrap(),
        ),
        (
            "SessionClaims",
            serde_json::to_value(session_claims()).unwrap(),
        ),
    ];
    for (def, value) in cases {
        assert!(token_errors(def, &value).is_empty(), "{def}: {value}");
        let keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
        for key in keys {
            let mut missing = value.clone();
            missing.as_object_mut().unwrap().remove(&key);
            assert!(
                !token_errors(def, &missing).is_empty(),
                "{def} without {key}"
            );
            let decoded = match def {
                "BootstrapClaims" => serde_json::from_value::<BootstrapClaims>(missing).is_err(),
                _ => serde_json::from_value::<SessionClaims>(missing).is_err(),
            };
            assert!(decoded, "{def} decodes without {key}");
        }
        let mut extra = value.clone();
        extra
            .as_object_mut()
            .unwrap()
            .insert("extra".to_owned(), json!(1));
        assert!(!token_errors(def, &extra).is_empty());
    }
}

#[test]
fn a_runner_token_splits_back_into_what_was_encoded() {
    let claims = serde_json::to_vec(&bootstrap_claims()).unwrap();
    let token = RunnerToken {
        kind: RunnerTokenKind::Bootstrap,
        claims: claims.clone(),
        signature: vec![7; 64],
    };
    let text = token.encode();
    assert!(text.starts_with("nsb1."));
    let split = RunnerToken::split(&text).unwrap();
    assert_eq!(split, token);
    assert_eq!(
        read_bootstrap_claims_unverified(&text).unwrap(),
        bootstrap_claims()
    );
    let mut signed = b"nessa-sandbox-bootstrap/v1".to_vec();
    signed.extend_from_slice(&claims);
    assert_eq!(split.signed_bytes(), signed);
    assert!(!format!("{split:?}").contains("sbx-"));

    let session = RunnerToken {
        kind: RunnerTokenKind::Session,
        claims: serde_json::to_vec(&session_claims()).unwrap(),
        signature: vec![1; 64],
    };
    assert_eq!(
        RunnerToken::split(&session.encode())
            .unwrap()
            .session_claims()
            .unwrap(),
        session_claims()
    );
    assert!(matches!(
        read_bootstrap_claims_unverified(&session.encode()),
        Err(RunnerTokenError::WrongKind {
            expected: RunnerTokenKind::Bootstrap
        })
    ));
}

#[test]
fn a_malformed_runner_token_is_refused_by_kind() {
    assert!(matches!(
        RunnerToken::split("nsb1.abc"),
        Err(RunnerTokenError::Shape)
    ));
    assert!(matches!(
        RunnerToken::split("nsb1.a.b.c"),
        Err(RunnerTokenError::Shape)
    ));
    assert!(matches!(
        RunnerToken::split("nt1.YQ.YQ"),
        Err(RunnerTokenError::UnknownPrefix)
    ));
    assert!(matches!(
        RunnerToken::split("nsb1.!!.YQ"),
        Err(RunnerTokenError::Encoding)
    ));
    assert!(matches!(
        read_bootstrap_claims_unverified("nsb1.YQ.YQ"),
        Err(RunnerTokenError::Claims(_))
    ));
}
