#![cfg(unix)]
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use nessa_conversation::mcp_servers::application::{
    EditProblem, Edited, InspectCut, InspectFailure, InspectedTool, InspectedUi, Inspection,
    ListedServer, LiveSetOutcome, McpServerAuditPhase, McpServerInitiator, McpServerOutcome,
    McpServerSettingsError, ServerList, ServerProblem,
};
use nessa_conversation::mcp_servers::domain::{ServerEdit, StdioServer};
use nessa_conversation::mcp_servers::infrastructure::settings_test_support::{
    absolute, config, entry, inspected_over, settings_at_full_size, settings_for, LeapingClock,
    MemoryFiles, RecordingAudit, ScriptedInspector,
};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{LaneSizes, Lanes, NotAdmitted, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::mcp_servers::{list_fits, McpServersArea, SignIns, StoredServers};
use nessa_mcp_authorization::application::{AuthorizeAnswer, ListedAuthorization, RevokeAnswer};
use nessa_mcp_authorization::domain::RemoteObservation;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use serde_json::{json, Value};
use uuid::Uuid;

const REMOTE: &str = "00000000-0000-4000-8000-000000000001";
const METHODS: [&str; 6] = [
    "mcpServers.list",
    "mcpServers.save",
    "mcpServers.remove",
    "mcpServers.inspect",
    "mcpServers.authorize",
    "mcpServers.revoke",
];

struct Gateway {
    areas: WayIn<StandInWire>,
}

impl Gateway {
    fn over(servers: Arc<dyn StoredServers>) -> Self {
        Self::with(Some(servers), None)
    }

    fn with(servers: Option<Arc<dyn StoredServers>>, sign_ins: Option<Arc<dyn SignIns>>) -> Self {
        let area = McpServersArea { servers, sign_ins };
        Self {
            areas: WayIn::new(area.routes(), StandInWire::default()),
        }
    }

    async fn asked(&self, gate: &StandInGate, method: &str, params: Value) -> Told {
        let ends = Arc::new(KeptEnds::default());
        let who = person("ann", "org");
        let request = self
            .areas
            .request(method, "frame".into(), params, connected(who), ends)
            .expect("the area has the method");
        let lanes = Lanes::new(LaneSizes {
            requests: 1,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        });
        let admitted = self.areas.admit(&lanes, request).expect("a lane is free");
        self.areas.answer(admitted, gate).await
    }

    async fn call(&self, method: &str, params: Value) -> (bool, Value) {
        match self.asked(&StandInGate::default(), method, params).await {
            Told::Answer(answer) => (true, answer),
            Told::Refusal(Refusal { code, details, .. }) => {
                (false, json!({"code": code, "details": details}))
            }
        }
    }

    async fn refusal(&self, method: &str, params: Value) -> (String, Happened) {
        match self.asked(&StandInGate::default(), method, params).await {
            Told::Refusal(Refusal { code, happened, .. }) => (code.to_owned(), happened),
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }
}

struct Scripted {
    list: Mutex<Result<ServerList, McpServerSettingsError>>,
    edits: Mutex<Result<Edited, McpServerSettingsError>>,
    inspects: Mutex<Result<Inspection, McpServerSettingsError>>,
    asked: Mutex<Vec<(McpServerInitiator, String)>>,
}

impl Scripted {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            list: Mutex::new(Ok(remotes())),
            edits: Mutex::new(Ok(Edited {
                revision: "next".into(),
                live_set: LiveSetOutcome::Replaced,
            })),
            inspects: Mutex::new(Ok(Inspection {
                tools: vec![],
                cut: None,
            })),
            asked: Mutex::default(),
        })
    }

    fn listing(list: ServerList) -> Gateway {
        let servers = Self::new();
        *servers.list.lock().unwrap() = Ok(list);
        Gateway::over(servers)
    }

    fn inspecting(inspection: Inspection) -> Gateway {
        let servers = Self::new();
        *servers.inspects.lock().unwrap() = Ok(inspection);
        Gateway::over(servers)
    }

    fn failing(error: &McpServerSettingsError) -> Arc<Self> {
        let servers = Self::new();
        *servers.list.lock().unwrap() = Err(error.clone());
        *servers.edits.lock().unwrap() = Err(error.clone());
        *servers.inspects.lock().unwrap() = Err(error.clone());
        servers
    }
}

#[async_trait]
impl StoredServers for Scripted {
    async fn list(&self) -> Result<ServerList, McpServerSettingsError> {
        self.list.lock().unwrap().clone()
    }

    async fn edit(
        &self,
        by: McpServerInitiator,
        revision: String,
        _: ServerEdit,
    ) -> Result<Edited, McpServerSettingsError> {
        self.asked.lock().unwrap().push((by, revision));
        self.edits.lock().unwrap().clone()
    }

    async fn inspect(
        &self,
        by: McpServerInitiator,
        name: &str,
    ) -> Result<Inspection, McpServerSettingsError> {
        self.asked.lock().unwrap().push((by, name.to_owned()));
        self.inspects.lock().unwrap().clone()
    }
}

struct Consent {
    begins: AuthorizeAnswer,
    facts: ListedAuthorization,
    asked: Mutex<Vec<String>>,
}

impl Consent {
    fn beginning(begins: AuthorizeAnswer) -> Arc<Self> {
        Self::of(
            begins,
            ListedAuthorization {
                phase: "ready",
                generation: 2,
                token_expired: false,
                refresh_failing: true,
                scope_required: false,
                remote: None,
                domains_digest: None,
            },
        )
    }

    fn standing(facts: ListedAuthorization) -> Arc<Self> {
        Self::of(AuthorizeAnswer::NotRequired, facts)
    }

    fn of(begins: AuthorizeAnswer, facts: ListedAuthorization) -> Arc<Self> {
        Arc::new(Self {
            begins,
            facts,
            asked: Mutex::default(),
        })
    }
}

#[async_trait]
impl SignIns for Consent {
    async fn begin(&self, server: Uuid, name: &str, url: &str) -> AuthorizeAnswer {
        let asked = format!("begin {server} {name} {url}");
        self.asked.lock().unwrap().push(asked);
        self.begins.clone()
    }

    async fn end(&self, server: Uuid) -> RevokeAnswer {
        self.asked.lock().unwrap().push(format!("end {server}"));
        RevokeAnswer {
            settled: false,
            local_drained: true,
            secret_deleted: true,
            remote: Some(RemoteObservation::Unconfirmed),
            evidence_acknowledged: true,
        }
    }

    async fn stands(&self, _: Uuid) -> Option<ListedAuthorization> {
        Some(self.facts.clone())
    }
}

fn row(name: &str, args: Vec<String>, remote: Option<&str>) -> ListedServer {
    ListedServer {
        server: StdioServer::new(name, "/usr/bin/python3", args),
        env_names: vec![],
        enabled: true,
        managed: false,
        remote_id: remote.map(str::to_owned),
        url: remote.map(|_| "https://mcp.example/mcp".to_owned()),
    }
}

fn remotes() -> ServerList {
    ServerList {
        revision: "now".into(),
        servers: vec![row("here", vec![], None), row("far", vec![], Some(REMOTE))],
    }
}

fn params(method: &str) -> Value {
    match method {
        "mcpServers.list" => json!({}),
        "mcpServers.save" => json!({"revision": "now", "server": {"kind": "remote",
            "name": "far", "url": "https://mcp.example/mcp", "enabled": true}}),
        "mcpServers.remove" => json!({"revision": "now", "name": "far"}),
        "mcpServers.inspect" => json!({"name": "far"}),
        _ => json!({"revision": "now", "id": REMOTE}),
    }
}

fn framed(id: &str, answer: &Value) -> usize {
    let frame = OutgoingMessage::Response(ResponseFrame::success(id, answer).unwrap());
    frame.to_wire_text().unwrap().len()
}

fn longest_id() -> String {
    "\u{1}".repeat(256)
}

#[tokio::test]
async fn spec_workarea_008_each_method_answers_what_its_owner_says() {
    let servers = Scripted::new();
    let consent = Consent::beginning(AuthorizeAnswer::PendingConsent {
        attempt_id: "attempt".into(),
        consent_url: "https://id.example/consent".into(),
        deadline_ms: 7,
    });
    let gateway = Gateway::with(Some(servers.clone()), Some(consent.clone()));
    let mut answers = Vec::new();
    for method in METHODS {
        let (ok, answer) = gateway.call(method, params(method)).await;
        assert!(ok, "{method}: {answer}");
        answers.push(answer);
    }
    assert_eq!(
        answers[0]["servers"][1],
        json!({"kind": "remote", "name": "far", "enabled": true, "managed": false, "id": REMOTE,
            "url": "https://mcp.example/mcp",
            "authorization": {"phase": "ready", "generation": 2, "tokenExpired": false,
                "refreshFailing": true, "scopeRequired": false}})
    );
    assert!(answers[0]["servers"][0].get("authorization").is_none());
    assert_eq!(answers[1], json!({"revision": "next", "live": true}));
    assert_eq!(answers[2], json!({"revision": "next", "live": true}));
    assert_eq!(answers[3], json!({"complete": true, "tools": []}));
    assert_eq!(
        answers[4],
        json!({"status": "pending_consent", "attemptId": "attempt",
            "consentUrl": "https://id.example/consent", "deadlineMs": 7})
    );
    assert_eq!(
        answers[5],
        json!({"settled": false, "localDrained": true, "secretDeleted": true,
            "remoteObservation": "unconfirmed", "evidenceAcknowledged": true})
    );
    assert_eq!(
        *consent.asked.lock().unwrap(),
        [
            format!("begin {REMOTE} far https://mcp.example/mcp"),
            format!("end {REMOTE}")
        ]
    );
    let asked = servers.asked.lock().unwrap();
    assert_eq!(asked.len(), 3);
    for (by, _) in asked.iter() {
        assert_eq!(
            (
                by.organization_id.as_str(),
                by.principal_id.as_str(),
                by.credential_id.as_str()
            ),
            ("org", "ann", "credential-ann")
        );
    }
}

#[tokio::test]
async fn spec_workarea_008_a_caller_the_gate_refuses_reaches_no_server() {
    let servers = Scripted::new();
    let consent = Consent::beginning(AuthorizeAnswer::NotRequired);
    let gateway = Gateway::with(Some(servers.clone()), Some(consent.clone()));
    let mut gate = StandInGate::default();
    gate.refuses = Some(NotAdmitted { code: "forbidden" });
    for method in METHODS {
        match gateway.asked(&gate, method, params(method)).await {
            Told::Refusal(Refusal { code, happened, .. }) => {
                assert_eq!((code, happened), ("forbidden", Happened::No), "{method}");
            }
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }
    assert!(servers.asked.lock().unwrap().is_empty());
    assert!(consent.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_009_a_gateway_with_nothing_to_manage_says_so() {
    let none = Gateway::with(None, None);
    for method in METHODS {
        assert_eq!(
            none.refusal(method, params(method)).await,
            ("mcp_servers_not_configured".to_owned(), Happened::No),
            "{method}"
        );
    }
    let no_sign_ins = Gateway::over(Scripted::new());
    for method in ["mcpServers.authorize", "mcpServers.revoke"] {
        assert_eq!(
            no_sign_ins.refusal(method, params(method)).await,
            ("mcp_servers_not_configured".to_owned(), Happened::No),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_009_a_refusal_says_whether_it_may_have_happened() {
    use Happened::{No, Unknown};
    use McpServerSettingsError as Why;
    let edits = ["mcpServers.save", "mcpServers.remove"];
    let inspect = ["mcpServers.inspect"];
    let lost = |applied, cause: Option<Why>| Why::AuditUnavailable {
        applied,
        cause: cause.map(Box::new),
    };
    for (why, methods, code, happened) in [
        (
            Why::Invalid(EditProblem::Server(ServerProblem::TooMany)),
            &edits[..1],
            "mcp_servers_invalid",
            No,
        ),
        (
            Why::ReservedName,
            &edits[..],
            "mcp_servers_reserved_name",
            No,
        ),
        (
            Why::ReservedName,
            &inspect[..],
            "mcp_servers_reserved_name",
            No,
        ),
        (Why::NotFound, &edits[..], "mcp_servers_not_found", No),
        (Why::NotFound, &inspect[..], "mcp_servers_not_found", No),
        (
            Why::RevisionConflict {
                revision: "new".into(),
            },
            &edits[..],
            "mcp_servers_revision_conflict",
            No,
        ),
        (Why::Busy, &edits[..], "mcp_servers_busy", No),
        (Why::Busy, &inspect[..], "mcp_servers_busy", No),
        (
            Why::ConfigInvalid,
            &METHODS[..],
            "mcp_servers_config_invalid",
            No,
        ),
        (
            Why::ConfigTooLarge,
            &METHODS[..],
            "mcp_servers_config_too_large",
            No,
        ),
        (
            Why::StorageUnavailable { applied: false },
            &METHODS[..],
            "mcp_servers_storage_unavailable",
            No,
        ),
        (
            Why::StorageUnavailable { applied: true },
            &edits[..],
            "mcp_servers_storage_unavailable",
            Unknown,
        ),
        (Why::Stopping, &edits[..], "mcp_servers_stopping", No),
        (Why::Stopping, &inspect[..], "mcp_servers_stopping", No),
        (
            Why::AuthorizationHeld,
            &edits[..],
            "mcp_servers_authorization_held",
            Unknown,
        ),
        (
            lost(false, Some(Why::NotFound)),
            &edits[..],
            "audit_unavailable",
            No,
        ),
        (lost(true, None), &edits[..], "audit_unavailable", Unknown),
        (lost(false, None), &inspect[..], "audit_unavailable", No),
        (lost(true, None), &inspect[..], "audit_unavailable", Unknown),
        (
            lost(false, Some(Why::Inspect(InspectFailure::Unreachable))),
            &inspect[..],
            "audit_unavailable",
            Unknown,
        ),
        (
            lost(false, Some(Why::Inspect(InspectFailure::SessionCollision))),
            &inspect[..],
            "audit_unavailable",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::StartFailed),
            &inspect[..],
            "mcp_server_start_failed",
            No,
        ),
        (
            Why::Inspect(InspectFailure::Unreachable),
            &inspect[..],
            "mcp_server_unreachable",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::SessionCollision),
            &inspect[..],
            "mcp_server_session_collision",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::TimedOut),
            &inspect[..],
            "mcp_server_timed_out",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::Gone),
            &inspect[..],
            "mcp_server_gone",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::Malformed),
            &inspect[..],
            "mcp_server_malformed",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::Unauthorized),
            &inspect[..],
            "mcp_server_unauthorized",
            Unknown,
        ),
        (
            Why::Inspect(InspectFailure::InsufficientScope),
            &inspect[..],
            "mcp_server_insufficient_scope",
            Unknown,
        ),
    ] {
        let consent = Consent::beginning(AuthorizeAnswer::NotRequired);
        let gateway = Gateway::with(Some(Scripted::failing(&why)), Some(consent));
        for method in methods {
            assert_eq!(
                gateway.refusal(method, params(method)).await,
                (code.to_owned(), happened),
                "{method}: {why:?}"
            );
        }
    }
}

#[tokio::test]
async fn spec_workarea_009_a_sign_in_that_did_not_begin_says_why() {
    for (answer, code, happened) in [
        (
            AuthorizeAnswer::StoreUnavailable,
            "mcp_servers_store_unavailable",
            Happened::No,
        ),
        (
            AuthorizeAnswer::RegistrationUnsupported,
            "mcp_servers_registration_unsupported",
            Happened::Unknown,
        ),
        (
            AuthorizeAnswer::DiscoveryFailed,
            "mcp_servers_discovery_failed",
            Happened::Unknown,
        ),
        (
            AuthorizeAnswer::AuditUnavailable,
            "audit_unavailable",
            Happened::Unknown,
        ),
        (AuthorizeAnswer::Busy, "mcp_servers_busy", Happened::Unknown),
        (
            AuthorizeAnswer::AuthorizationIncomplete,
            "mcp_servers_authorization_incomplete",
            Happened::Unknown,
        ),
    ] {
        let gateway = Gateway::with(Some(Scripted::new()), Some(Consent::beginning(answer)));
        assert_eq!(
            gateway
                .refusal("mcpServers.authorize", params("mcpServers.authorize"))
                .await,
            (code.to_owned(), happened)
        );
    }
    for (answer, expected) in [
        (
            AuthorizeAnswer::NotRequired,
            json!({"status": "not_required"}),
        ),
        (
            AuthorizeAnswer::Ready { generation: 3 },
            json!({"status": "ready", "generation": 3}),
        ),
    ] {
        let gateway = Gateway::with(Some(Scripted::new()), Some(Consent::beginning(answer)));
        assert_eq!(
            gateway
                .call("mcpServers.authorize", params("mcpServers.authorize"))
                .await,
            (true, expected)
        );
    }
}

#[tokio::test]
async fn spec_workarea_009_only_a_remote_server_at_the_listed_revision_is_signed_in_or_out() {
    let consent = Consent::beginning(AuthorizeAnswer::NotRequired);
    let gateway = Gateway::with(Some(Scripted::new()), Some(consent.clone()));
    let unknown = REMOTE.replace('1', "2");
    for method in ["mcpServers.authorize", "mcpServers.revoke"] {
        for (params, expected) in [
            (
                json!({"revision": "old", "id": REMOTE}),
                json!({"code": "mcp_servers_revision_conflict", "details": {"revision": "now"}}),
            ),
            (
                json!({"revision": "now", "id": unknown}),
                json!({"code": "mcp_servers_not_found", "details": null}),
            ),
            (
                json!({"revision": "now", "id": "here"}),
                json!({"code": "invalid_request", "details": null}),
            ),
        ] {
            assert_eq!(
                gateway.call(method, params).await,
                (false, expected),
                "{method}"
            );
        }
    }
    assert!(consent.asked.lock().unwrap().is_empty());
}

fn tool(name: String, sources: usize) -> InspectedTool {
    let source = |n: usize| format!("https://{}.example.com", "d".repeat(400 + n % 7));
    InspectedTool {
        name,
        read_only_hint: None,
        destructive_hint: None,
        ui: (sources > 0).then(|| InspectedUi {
            uri: "ui://a/chart.html".into(),
            csp: UiCsp::new((0..sources).map(source).collect(), vec![], vec![], vec![]).unwrap(),
            permissions: UiPermissions::default(),
        }),
    }
}

#[tokio::test]
async fn spec_workarea_010_an_inspection_past_the_frame_drops_tools_from_the_end() {
    for (cut, said) in [(None, "bytes"), (Some(InspectCut::Ui), "ui")] {
        let gateway = Scripted::inspecting(Inspection {
            tools: (0..64).map(|n| tool(format!("tool_{n}"), 8)).collect(),
            cut,
        });
        let (ok, answer) = gateway
            .call("mcpServers.inspect", json!({"name": "a"}))
            .await;
        assert!(ok);
        assert!(framed(&longest_id(), &answer) <= MAX_PAYLOAD_BYTES as usize);
        assert_eq!(answer["complete"], false);
        assert_eq!(answer["cut"], said);
        let kept = answer["tools"].as_array().unwrap();
        assert!(!kept.is_empty() && kept.len() < 64, "{}", kept.len());
        for (index, each) in kept.iter().enumerate() {
            assert_eq!(each["name"], format!("tool_{index}"));
        }
    }
}

#[tokio::test]
async fn spec_workarea_010_an_inspection_is_whole_up_to_the_last_byte() {
    let answered = |padding: usize| async move {
        let gateway = Scripted::inspecting(Inspection {
            tools: vec![tool("first".into(), 0), tool("p".repeat(padding), 0)],
            cut: None,
        });
        gateway
            .call("mcpServers.inspect", json!({"name": "a"}))
            .await
            .1
    };
    let limit = MAX_PAYLOAD_BYTES as usize;
    let edge = 1 + limit - framed(&longest_id(), &answered(1).await);
    let whole = answered(edge).await;
    assert_eq!(framed(&longest_id(), &whole), limit);
    assert_eq!(whole["complete"], true);
    assert_eq!(whole["tools"].as_array().unwrap().len(), 2);
    let cut = answered(edge + 1).await;
    assert_eq!(
        (&cut["complete"], &cut["cut"]),
        (&json!(false), &json!("bytes"))
    );
    assert_eq!(cut["tools"].as_array().unwrap().len(), 1);
    assert_eq!(cut["tools"][0]["name"], "first");
}

#[tokio::test]
async fn spec_workarea_010_a_list_past_the_frame_is_refused_with_its_revision() {
    let padded = |padding: usize| ServerList {
        revision: "r".repeat(64),
        servers: vec![row("s", vec!["p".repeat(padding)], None)],
    };
    let limit = MAX_PAYLOAD_BYTES as usize;
    let (_, small) = Scripted::listing(padded(1))
        .call("mcpServers.list", json!({}))
        .await;
    let edge = 1 + limit - framed(&longest_id(), &small);
    let (ok, whole) = Scripted::listing(padded(edge))
        .call("mcpServers.list", json!({}))
        .await;
    assert!(ok);
    assert_eq!(framed(&longest_id(), &whole), limit);
    assert!(list_fits(&padded(edge)));
    assert!(!list_fits(&padded(edge + 1)));
    assert_eq!(
        Scripted::listing(padded(edge + 1))
            .call("mcpServers.list", json!({}))
            .await,
        (
            false,
            json!({"code": "mcp_servers_config_too_large",
                "details": {"revision": "r".repeat(64)}})
        )
    );
}

#[tokio::test]
async fn spec_workarea_010_a_list_that_fits_still_fits_once_its_servers_are_signed_in() {
    let servers = |padding: usize| ServerList {
        revision: "r".repeat(64),
        servers: (0..8)
            .map(|n| {
                let long = padding / 8 + usize::from(n < padding % 8);
                let mut remote = row(&format!("s{n}"), vec![], Some(REMOTE));
                remote.url = Some(format!("https://a.example/{}", "u".repeat(long)));
                remote
            })
            .collect(),
    };
    let edge = (1..MAX_PAYLOAD_BYTES as usize)
        .collect::<Vec<_>>()
        .partition_point(|padding| list_fits(&servers(*padding)));
    assert!(list_fits(&servers(edge)) && !list_fits(&servers(edge + 1)));
    let scripted = Scripted::new();
    *scripted.list.lock().unwrap() = Ok(servers(edge));
    let consent = Consent::standing(ListedAuthorization {
        phase: "authorization_incomplete",
        generation: u64::MAX,
        token_expired: false,
        refresh_failing: false,
        scope_required: false,
        remote: Some(RemoteObservation::Acknowledged),
        domains_digest: Some("d".repeat(64)),
    });
    let gateway = Gateway::with(Some(scripted), Some(consent));
    let (ok, answer) = gateway.call("mcpServers.list", json!({})).await;
    assert!(ok, "{answer}");
    assert_eq!(framed(&longest_id(), &answer), MAX_PAYLOAD_BYTES as usize);
}

#[tokio::test]
async fn spec_workarea_008_stored_servers_carry_names_only_and_typed_refusals() {
    let files = MemoryFiles::holding(config(vec![]));
    let audit = Arc::new(RecordingAudit::default());
    let (settings, _) = settings_for(files.clone(), audit.clone());
    let settings = Arc::new(settings);
    let gateway = Gateway::over(settings.clone());
    let list = || async {
        let (ok, listed) = gateway.call("mcpServers.list", json!({})).await;
        assert!(ok, "{listed}");
        listed
    };
    let listed = list().await;
    assert_eq!(listed["servers"][0]["kind"], "stdio");
    assert_eq!(listed["servers"][0]["managed"], true);
    let command = absolute("/usr/bin/python3");
    let input = |env: Value| {
        json!({"kind": "stdio", "name": "mcptest", "command": command,
            "args": ["/s.py"], "env": env, "enabled": true})
    };
    let (ok, saved) = gateway
        .call(
            "mcpServers.save",
            json!({"revision": listed["revision"],
            "server": input(json!([{"name": "API_TOKEN", "value": "secret-value"}]))}),
        )
        .await;
    assert!(ok, "{saved}");
    assert_eq!(saved["live"], true, "{saved}");
    let listed = list().await;
    assert_eq!(listed["revision"], saved["revision"]);
    assert_eq!(
        listed["servers"][0],
        json!({"kind": "stdio", "name": "mcptest", "command": command,
            "args": ["/s.py"], "envNames": ["API_TOKEN"], "enabled": true, "managed": false})
    );
    assert!(!listed.to_string().contains("secret-value"));
    let (ok, kept) = gateway
        .call(
            "mcpServers.save",
            json!({"revision": listed["revision"],
            "server": input(json!([{"name": "API_TOKEN", "value": null}]))}),
        )
        .await;
    assert!(ok, "{kept}");
    assert_eq!(
        files.document()["agents"]["mcpServers"][0]["env"],
        json!({"API_TOKEN": "secret-value"})
    );
    let refusals = [
        (
            "mcpServers.save",
            json!({"revision": "stale", "server": input(json!([]))}),
            json!({"code": "mcp_servers_revision_conflict",
                "details": {"revision": kept["revision"]}}),
        ),
        (
            "mcpServers.save",
            json!({"revision": kept["revision"],
                "server": input(json!([{"name": "NEVER", "value": null}]))}),
            json!({"code": "mcp_servers_invalid",
                "details": {"problem": "environment_value_missing", "server": "mcptest",
                    "name": "NEVER"}}),
        ),
        (
            "mcpServers.remove",
            json!({"revision": kept["revision"], "name": "nessa"}),
            json!({"code": "mcp_servers_reserved_name", "details": null}),
        ),
        (
            "mcpServers.remove",
            json!({"revision": kept["revision"], "name": "unknown"}),
            json!({"code": "mcp_servers_not_found", "details": null}),
        ),
        (
            "mcpServers.save",
            json!({"revision": kept["revision"],
                "server": {"kind": "remote", "name": "x", "command": "/x", "args": [],
                    "env": [], "enabled": true}}),
            json!({"code": "invalid_request", "details": null}),
        ),
        (
            "mcpServers.list",
            json!({"extra": true}),
            json!({"code": "invalid_request", "details": null}),
        ),
        (
            "mcpServers.save",
            json!({"revision": kept["revision"],
                "server": input(json!([{"name": "API_TOKEN"}]))}),
            json!({"code": "invalid_request", "details": null}),
        ),
        (
            "mcpServers.save",
            json!({"revision": kept["revision"],
                "server": input(json!([{"name": "1BAD", "value": "v"}]))}),
            json!({"code": "mcp_servers_invalid",
                "details": {"problem": "environment_name", "server": "mcptest",
                    "name": "1BAD"}}),
        ),
    ];
    for (method, params, expected) in refusals {
        assert_eq!(
            gateway.call(method, params.clone()).await,
            (false, expected),
            "{method} {params}"
        );
    }
    files.fail_publish.store(true, SeqCst);
    assert_eq!(
        gateway
            .call(
                "mcpServers.save",
                json!({"revision": kept["revision"], "server": input(json!([]))}),
            )
            .await,
        (
            false,
            json!({"code": "mcp_servers_storage_unavailable",
                "details": {"applied": false}})
        )
    );
    files.fail_publish.store(false, SeqCst);
    files.fail_sync.store(true, SeqCst);
    assert_eq!(
        gateway
            .call(
                "mcpServers.save",
                json!({"revision": kept["revision"],
                "server": input(json!([{"name": "API_TOKEN", "value": null}]))}),
            )
            .await,
        (
            false,
            json!({"code": "mcp_servers_storage_unavailable",
                "details": {"applied": true}})
        )
    );
    files.fail_sync.store(false, SeqCst);
    let kept = list().await;
    audit.fail_outcome.store(true, SeqCst);
    assert_eq!(
        gateway
            .call(
                "mcpServers.remove",
                json!({"revision": kept["revision"], "name": "unknown"}),
            )
            .await,
        (
            false,
            json!({"code": "audit_unavailable",
                "details": {"applied": false, "code": "mcp_servers_not_found"}})
        )
    );
    assert_eq!(
        gateway
            .call(
                "mcpServers.remove",
                json!({"revision": kept["revision"], "name": "mcptest"}),
            )
            .await,
        (
            false,
            json!({"code": "audit_unavailable", "details": {"applied": true}})
        )
    );
    let mut hand_added = files.document();
    hand_added["agents"]["mcpServers"] = json!([
        {"name": "hand-added", "command": "relative/server", "args": []}
    ]);
    *files.bytes.lock().unwrap() = Some(serde_json::to_vec(&hand_added).unwrap());
    audit.fail_outcome.store(false, SeqCst);
    let listed = list().await;
    assert_eq!(
        gateway
            .call(
                "mcpServers.save",
                json!({"revision": listed["revision"], "server": input(json!([]))}),
            )
            .await,
        (
            false,
            json!({"code": "mcp_servers_invalid",
                "details": {"problem": "command", "server": "hand-added"}})
        )
    );
    settings.close();
    assert_eq!(
        gateway
            .call(
                "mcpServers.remove",
                json!({"revision": listed["revision"], "name": "hand-added"}),
            )
            .await,
        (
            false,
            json!({"code": "mcp_servers_stopping", "details": null})
        )
    );
}

#[tokio::test]
async fn spec_workarea_008_an_inspection_answers_typed_tools_and_typed_failures() {
    let inspector = Arc::new(ScriptedInspector::default());
    let (settings, _) = inspected_over(
        MemoryFiles::holding(config(vec![entry("a")])),
        Arc::new(RecordingAudit::default()),
        Arc::new(LeapingClock::default()),
        inspector.clone(),
    );
    let settings = Arc::new(settings);
    let gateway = Gateway::over(settings.clone());
    *inspector.answer.lock().unwrap() = Ok(Inspection {
        tools: vec![
            InspectedTool {
                name: "chart".into(),
                read_only_hint: Some(true),
                destructive_hint: Some(false),
                ui: Some(InspectedUi {
                    uri: "ui://a/chart.html".into(),
                    csp: UiCsp::new(
                        vec!["https://api.example.com".into()],
                        vec![],
                        vec![],
                        vec![],
                    )
                    .unwrap(),
                    permissions: UiPermissions {
                        camera: true,
                        ..UiPermissions::default()
                    },
                }),
            },
            InspectedTool {
                name: "plain".into(),
                read_only_hint: None,
                destructive_hint: None,
                ui: None,
            },
        ],
        cut: Some(InspectCut::Tools),
    });
    let inspect = |name: &str| {
        let params = json!({"name": name});
        let gateway = &gateway;
        async move { gateway.call("mcpServers.inspect", params).await }
    };
    assert_eq!(
        inspect("a").await,
        (
            true,
            json!({"complete": false, "cut": "tools", "tools": [
                {"name": "chart", "readOnlyHint": true, "destructiveHint": false,
                    "ui": {"uri": "ui://a/chart.html",
                        "csp": {"connectDomains": ["https://api.example.com"],
                            "resourceDomains": [], "frameDomains": [], "baseUriDomains": []},
                        "permissions": {"camera": true, "microphone": false,
                            "geolocation": false, "clipboardWrite": false}}},
                {"name": "plain"},
            ]})
        )
    );
    for (failure, expected) in [
        (
            InspectFailure::StartFailed,
            json!({"code": "mcp_server_start_failed", "details": null}),
        ),
        (
            InspectFailure::TimedOut,
            json!({"code": "mcp_server_timed_out", "details": null}),
        ),
        (
            InspectFailure::Gone,
            json!({"code": "mcp_server_gone", "details": null}),
        ),
        (
            InspectFailure::Malformed,
            json!({"code": "mcp_server_malformed", "details": null}),
        ),
        (
            InspectFailure::Stopping,
            json!({"code": "mcp_servers_stopping", "details": null}),
        ),
        (
            InspectFailure::Invalid(ServerProblem::EnvironmentName {
                server: "a".into(),
                name: "1BAD".into(),
            }),
            json!({"code": "mcp_servers_invalid",
                "details": {"problem": "environment_name", "server": "a", "name": "1BAD"}}),
        ),
        (
            InspectFailure::RemoteError {
                code: -32002,
                message: "no\nsuch".into(),
            },
            json!({"code": "mcp_server_remote_error",
                "details": {"code": -32002, "message": "no such"}}),
        ),
        (
            InspectFailure::RemoteError {
                code: i64::MAX,
                message: "far".into(),
            },
            json!({"code": "mcp_server_remote_error", "details": null}),
        ),
    ] {
        *inspector.answer.lock().unwrap() = Err(failure);
        assert_eq!(inspect("a").await, (false, expected));
    }
    *inspector.answer.lock().unwrap() = Ok(Inspection {
        tools: vec![],
        cut: Some(InspectCut::Stopping),
    });
    assert_eq!(
        inspect("a").await,
        (
            true,
            json!({"complete": false, "cut": "stopping", "tools": []})
        )
    );
    assert_eq!(
        inspect("unknown").await,
        (
            false,
            json!({"code": "mcp_servers_not_found", "details": null})
        )
    );
    assert_eq!(
        gateway.call("mcpServers.inspect", json!({})).await,
        (false, json!({"code": "invalid_request", "details": null}))
    );
}

#[tokio::test]
async fn spec_workarea_008_a_remove_answers_whether_the_list_went_live() {
    let files = MemoryFiles::holding(config(
        (0..17)
            .map(|index| entry(&format!("s{index:02}")))
            .collect(),
    ));
    let (settings, _) = settings_for(files, Arc::new(RecordingAudit::default()));
    let settings = Arc::new(settings);
    let gateway = Gateway::over(settings.clone());
    let (_, listed) = gateway.call("mcpServers.list", json!({})).await;
    let mut revision = listed["revision"].clone();
    for (name, live) in [("s16", false), ("s15", true)] {
        let (ok, removed) = gateway
            .call(
                "mcpServers.remove",
                json!({"revision": revision, "name": name}),
            )
            .await;
        assert!(ok, "{removed}");
        assert_eq!(removed["live"], live, "{name}: {removed}");
        revision = removed["revision"].clone();
    }
}

#[tokio::test]
async fn spec_workarea_010_a_save_whose_list_would_not_fit_is_refused_and_a_remove_recovers() {
    let stored = |padding: usize| {
        (0..15)
            .map(|index| {
                let arg = if index == 0 {
                    "/s0.py".to_owned()
                } else {
                    "p".repeat(padding)
                };
                json!({"name": format!("s{index}"),
                    "command": absolute("/usr/bin/python3"), "args": [arg]})
            })
            .collect::<Vec<_>>()
    };
    let bare = serde_json::to_vec(&config(stored(0))).unwrap().len();
    let padding = (65_000 - bare) / 14;
    let document = config(stored(padding));
    assert!(serde_json::to_vec(&document).unwrap().len() <= 65_536);
    let files = MemoryFiles::holding(document);
    let audit = Arc::new(RecordingAudit::default());
    let (settings, _) = settings_at_full_size(files.clone(), audit.clone(), list_fits);
    let settings = Arc::new(settings);
    let gateway = Gateway::over(settings.clone());
    let (ok, refused) = gateway.call("mcpServers.list", json!({})).await;
    assert!(!ok);
    assert_eq!(refused["code"], "mcp_servers_config_too_large");
    let revision = refused["details"]["revision"].clone();
    assert!(revision.is_string(), "{refused}");
    let (ok, removed) = gateway
        .call(
            "mcpServers.remove",
            json!({"revision": revision, "name": "s0"}),
        )
        .await;
    assert!(ok, "{removed}");
    let (ok, refused) = gateway.call("mcpServers.list", json!({})).await;
    assert!(!ok);
    assert_eq!(
        refused,
        json!({"code": "mcp_servers_config_too_large",
            "details": {"revision": removed["revision"]}})
    );
    let (ok, removed) = gateway
        .call(
            "mcpServers.remove",
            json!({"revision": removed["revision"], "name": "s1"}),
        )
        .await;
    assert!(ok, "{removed}");
    let (ok, listed) = gateway.call("mcpServers.list", json!({})).await;
    assert!(ok, "{listed}");
    assert_eq!(listed["revision"], removed["revision"]);
    assert_eq!(listed["servers"].as_array().unwrap().len(), 14);
    let old = files.current();
    let (ok, answer) = gateway
        .call(
            "mcpServers.save",
            json!({"revision": listed["revision"], "server": {"kind": "stdio",
            "name": "s1", "command": absolute("/usr/bin/python3"),
            "args": ["p".repeat(padding)], "env": [], "enabled": true}}),
        )
        .await;
    assert_eq!(
        (ok, answer),
        (
            false,
            json!({"code": "mcp_servers_config_too_large", "details": null})
        )
    );
    assert_eq!(files.current(), old);
    let records = audit.records();
    assert!(matches!(
        &records.last().unwrap().phase,
        McpServerAuditPhase::Outcome(McpServerOutcome::Refused {
            reason: "config_too_large",
            ..
        })
    ));
}
