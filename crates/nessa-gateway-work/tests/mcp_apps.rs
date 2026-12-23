use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::tools::MAX_MCP_NAME_BYTES;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions, MAX_UI_URI_BYTES};
use nessa_contract_work::{
    limits::MAX_MCP_CONTEXT_BYTES,
    shapes::{McpReadResourceResult, McpUiCsp, McpUiPermissions},
};
use nessa_conversation::application::{
    ConversationCaller, McpAppCall, McpAppContextUpdate, McpAppMessage, McpAppRead, McpAppRef,
    McpAppResource, MAX_RESOURCE_META_BYTES,
};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{LaneSizes, Lanes, NotAdmitted, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::chat_refusals::ChatFailed;
use nessa_gateway_work::mcp_apps::{AppCalls, McpAppsArea};
use nessa_product_codecs::mcp_apps::remote_details;
use nessa_product_values::{limits::MAX_MCP_MESSAGE_BYTES, shapes::ConversationErrorCode as Code};
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "abcdefab-cdef-4abc-8def-abcdefabcdef";
const MOUNT: &str = "6f1d6c0e-8f8c-4a52-9b8e-1f6c3d2a4b5c";
const METHODS: [&str; 5] = [
    "mcp.callTool",
    "mcp.readResource",
    "mcp.sendMessage",
    "mcp.updateModelContext",
    "mcp.releaseApp",
];

fn params(method: &str) -> Value {
    let mut params = json!({
        "conversationId": CHAT,
        "requestId": "r-1",
        "app": { "executionId": "e", "toolId": "t", "instanceId": MOUNT },
    });
    let own = match method {
        "mcp.callTool" => json!({ "server": "notes", "tool": "add", "argumentsJson": "{\"a\":1}" }),
        "mcp.readResource" => json!({ "server": "notes", "uri": "ui://notes/board" }),
        "mcp.sendMessage" => json!({ "server": "notes", "text": "Hello" }),
        "mcp.updateModelContext" => {
            json!({ "server": "notes", "text": "Row 3", "structuredContentJson": "{\"row\":3}" })
        }
        _ => json!({}),
    };
    let own = own.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(own);
    params
}

fn with(method: &str, field: &str, value: Value) -> Value {
    let mut params = params(method);
    params[field] = value;
    params
}

fn resource() -> McpAppResource {
    McpAppResource {
        uri: "ui://notes/board".into(),
        size: 12,
        sha256: "f".repeat(64),
        ticket: "t".repeat(43),
        csp: UiCsp::default(),
        permissions: UiPermissions {
            microphone: true,
            ..UiPermissions::default()
        },
        domain: Some("notes.example".into()),
        prefers_border: Some(false),
    }
}

#[derive(Default)]
struct Scripted {
    fails: Option<ChatFailed>,
    asked: Mutex<Vec<String>>,
}

impl Scripted {
    fn failing(failed: ChatFailed) -> Arc<Self> {
        Arc::new(Self {
            fails: Some(failed),
            asked: Mutex::default(),
        })
    }

    fn told<T>(
        &self,
        chat: &ConversationId,
        by: &ConversationCaller,
        app: &McpAppRef,
        asked: String,
        answer: T,
    ) -> Result<T, ChatFailed> {
        let McpAppRef {
            execution_id,
            tool_id,
            instance_id,
        } = app;
        let (who, request) = (by.principal_id.as_str(), &by.action_id);
        self.asked.lock().unwrap().push(format!(
            "{chat} {who} {request} {execution_id}/{tool_id}/{instance_id} {asked}"
        ));
        self.fails.clone().map_or(Ok(answer), Err)
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

#[async_trait]
impl AppCalls for Scripted {
    async fn call_tool(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        call: McpAppCall,
    ) -> Result<String, ChatFailed> {
        let asked = format!("{} {} {:?}", call.server, call.tool, call.arguments_json);
        self.told(&chat, &by, &call.app, asked, "{\"content\":[]}".into())
    }

    async fn read_resource(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        read: McpAppRead,
    ) -> Result<McpAppResource, ChatFailed> {
        let asked = format!("{} {}", read.server, read.uri);
        self.told(&chat, &by, &read.app, asked, resource())
    }

    async fn send_message(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        message: McpAppMessage,
    ) -> Result<String, ChatFailed> {
        let asked = format!("{} {}", message.server, message.text);
        self.told(&chat, &by, &message.app, asked, "app-1".into())
    }

    async fn set_context(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        update: McpAppContextUpdate,
    ) -> Result<(), ChatFailed> {
        let asked = format!(
            "{} {:?} {:?}",
            update.server, update.text, update.structured_content_json
        );
        self.told(&chat, &by, &update.app, asked, ())
    }

    async fn release(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        app: McpAppRef,
    ) -> Result<(), ChatFailed> {
        self.told(&chat, &by, &app, "released".into(), ())
    }
}

async fn asked(
    calls: Option<Arc<dyn AppCalls>>,
    gate: &StandInGate,
    method: &str,
    params: Value,
) -> Told {
    let areas = WayIn::new(McpAppsArea { calls }.routes(), StandInWire::default());
    let who = person("ann", "org");
    let request = areas
        .request(
            method,
            "frame".into(),
            params,
            connected(who),
            Arc::new(KeptEnds::default()),
        )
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
    let admitted = areas.admit(&lanes, request).expect("a lane is free");
    areas.answer(admitted, gate).await
}

async fn refusal(calls: Option<Arc<dyn AppCalls>>, method: &str, params: Value) -> Refusal {
    match asked(calls, &StandInGate::default(), method, params).await {
        Told::Refusal(refusal) => refusal,
        Told::Answer(answer) => panic!("{method} was answered: {answer}"),
    }
}

#[tokio::test]
async fn spec_workarea_035_every_method_passes_on_what_the_window_asked() {
    let calls = Arc::new(Scripted::default());
    let who = format!("{CHAT} ann r-1 e/t/{MOUNT}");
    let changed = json!({ "requestId": "r-1", "applied": true });
    let read = json!({
        "uri": "ui://notes/board",
        "mimeType": "text/html;profile=mcp-app",
        "size": 12,
        "sha256": "f".repeat(64),
        "ticket": "t".repeat(43),
        "expiresInMs": 60_000,
        "csp": {
            "connectDomains": [], "resourceDomains": [], "frameDomains": [], "baseUriDomains": []
        },
        "permissions": {
            "camera": false, "microphone": true, "geolocation": false, "clipboardWrite": false
        },
        "domain": "notes.example",
        "prefersBorder": false,
    });
    for (method, sent, answered) in [
        (
            "mcp.callTool",
            "notes add Some(\"{\\\"a\\\":1}\")",
            json!({ "resultJson": "{\"content\":[]}" }),
        ),
        ("mcp.readResource", "notes ui://notes/board", read),
        (
            "mcp.sendMessage",
            "notes Hello",
            json!({ "executionId": "app-1" }),
        ),
        (
            "mcp.updateModelContext",
            "notes Some(\"Row 3\") Some(\"{\\\"row\\\":3}\")",
            changed.clone(),
        ),
        ("mcp.releaseApp", "released", changed),
    ] {
        let gate = StandInGate::default();
        match asked(Some(calls.clone()), &gate, method, params(method)).await {
            Told::Answer(answer) => assert_eq!(answer, answered, "{method}"),
            Told::Refusal(refusal) => panic!("{method}: {}", refusal.code),
        }
        assert_eq!(calls.asked(), [format!("{who} {sent}")], "{method}");
    }
}

#[tokio::test]
async fn spec_workarea_035_a_request_past_its_bounds_reaches_no_chat() {
    let calls = Arc::new(Scripted::default());
    let app =
        |mount: &str| json!({ "executionId": "e", "toolId": "t", "instanceId": mount.to_owned() });
    let long_name = "x".repeat(MAX_MCP_NAME_BYTES + 1);
    let mut refused = vec![
        ("mcp.callTool", "tool", json!("")),
        ("mcp.callTool", "tool", json!(long_name)),
        (
            "mcp.readResource",
            "uri",
            json!("u".repeat(MAX_UI_URI_BYTES + 1)),
        ),
        ("mcp.sendMessage", "text", json!("")),
        (
            "mcp.sendMessage",
            "text",
            json!("x".repeat(MAX_MCP_MESSAGE_BYTES + 1)),
        ),
        (
            "mcp.updateModelContext",
            "text",
            json!("x".repeat(MAX_MCP_CONTEXT_BYTES + 1)),
        ),
        (
            "mcp.updateModelContext",
            "structuredContentJson",
            json!("x".repeat(MAX_MCP_CONTEXT_BYTES + 1)),
        ),
    ];
    for method in METHODS {
        refused.push((method, "conversationId", json!(CHAT.to_uppercase())));
        refused.push((method, "app", app(&MOUNT.to_uppercase())));
        if method != "mcp.releaseApp" {
            refused.push((method, "server", json!("")));
            refused.push((method, "server", json!(long_name)));
        }
    }
    for (method, field, value) in refused {
        let params = with(method, field, value);
        let refusal = refusal(Some(calls.clone()), method, params).await;
        assert_eq!(
            (refusal.code, refusal.happened),
            ("invalid_request", Happened::No),
            "{method} {field}"
        );
    }
    assert!(calls.asked().is_empty());
}

#[tokio::test]
async fn spec_workarea_035_a_refused_caller_and_a_gateway_without_chats_do_nothing() {
    for method in METHODS {
        let calls = Arc::new(Scripted::default());
        let mut gate = StandInGate::default();
        gate.refuses = Some(NotAdmitted { code: "forbidden" });
        let told = asked(Some(calls.clone()), &gate, method, params(method)).await;
        assert!(matches!(told, Told::Refusal(_)), "{method}");
        assert!(calls.asked().is_empty(), "{method}");
        let refusal = refusal(None, method, params(method)).await;
        assert_eq!(
            (refusal.code, refusal.happened),
            ("unknown_method", Happened::No),
            "{method}"
        );
    }
}

fn failed(code: Code, nothing_happened: bool) -> ChatFailed {
    ChatFailed {
        code,
        remote: None,
        exit: None,
        nothing_happened,
    }
}

#[tokio::test]
async fn spec_workarea_036_each_method_says_why_and_whether_anything_happened() {
    let opens = &METHODS[..4];
    let asks = ["mcp.callTool", "mcp.sendMessage"].as_slice();
    let reaches = ["mcp.callTool", "mcp.readResource"].as_slice();
    let sends = ["mcp.sendMessage"].as_slice();
    for (methods, codes) in [
        (
            METHODS.as_slice(),
            &[Code::ConversationNotFound, Code::ConversationDeleted][..],
        ),
        (
            opens,
            &[
                Code::McpAppUnknown,
                Code::McpServerMismatch,
                Code::McpCancelled,
                Code::DeferredSourceChanged,
                Code::ApprovalModeUnavailable,
                Code::ModelNotOfferedByProvider,
                Code::AuditUnavailable,
            ],
        ),
        (asks, &[Code::McpApprovalDenied, Code::McpApprovalExpired]),
        (
            reaches,
            &[
                Code::McpTimedOut,
                Code::McpResultTooLarge,
                Code::McpUnreachable,
            ],
        ),
        (
            sends,
            &[
                Code::TurnRunning,
                Code::SubmissionUnresolved,
                Code::ApprovalModeNotApplied,
                Code::ModelChangeUncertain,
            ],
        ),
        (&["mcp.updateModelContext"], &[Code::McpRequestTooLarge]),
        (&["mcp.callTool"], &[Code::McpToolNotForApp]),
    ] {
        for (method, code) in methods
            .iter()
            .flat_map(|m| codes.iter().map(move |c| (*m, *c)))
        {
            for (nothing, happened) in [(true, Happened::No), (false, Happened::Unknown)] {
                let calls = Scripted::failing(failed(code, nothing));
                let refusal = refusal(Some(calls), method, params(method)).await;
                assert_eq!(
                    (refusal.code, refusal.happened),
                    (code.as_str(), happened),
                    "{method}"
                );
                assert_eq!(refusal.details, None);
            }
        }
    }
}

#[tokio::test]
async fn spec_workarea_036_a_busy_lane_an_unlisted_code_and_a_servers_own_error() {
    for (code, nothing, told, happened) in [
        (
            Code::TemporarilyUnavailable,
            false,
            "temporarily_unavailable",
            Happened::Unknown,
        ),
        (Code::InvalidRequest, true, "invalid_request", Happened::No),
        (
            Code::RuleStale,
            true,
            "temporarily_unavailable",
            Happened::No,
        ),
    ] {
        let calls = Scripted::failing(failed(code, nothing));
        let refusal = refusal(Some(calls), "mcp.releaseApp", params("mcp.releaseApp")).await;
        assert_eq!((refusal.code, refusal.happened), (told, happened));
    }
    for remote in [remote_details(-32_602, "bad\nparams"), None] {
        let calls = Scripted::failing(ChatFailed {
            remote: remote.clone(),
            exit: None,
            ..failed(Code::McpRemoteError, false)
        });
        let refusal = refusal(Some(calls), "mcp.callTool", params("mcp.callTool")).await;
        assert_eq!(
            (refusal.code, refusal.happened),
            ("mcp_remote_error", Happened::Unknown)
        );
        let details = remote.map(|_| json!({ "code": -32_602, "message": "bad params" }));
        assert_eq!(refusal.details, details);
    }
}

#[test]
fn spec_workarea_035_the_largest_resource_is_answered_within_one_message() {
    let uri = format!("ui://{}", "u".repeat(2000));
    let domain = "d".repeat(512);
    let fixed = serde_json::to_vec(&json!({
        "uri": uri, "connect": [], "resource": [], "frame": [], "baseUri": [], "domain": domain,
    }))
    .unwrap()
    .len();
    let per_source = (MAX_RESOURCE_META_BYTES - fixed) / (4 * 64);
    let list = vec!["\"".repeat((per_source - 3) / 2); 64];
    let result = McpReadResourceResult {
        uri,
        mime_type: "text/html;profile=mcp-app".into(),
        size: 4 * 1024 * 1024,
        sha256: "f".repeat(64),
        ticket: "t".repeat(43),
        expires_in_ms: 60_000,
        csp: McpUiCsp {
            connect_domains: list.clone(),
            resource_domains: list.clone(),
            frame_domains: list.clone(),
            base_uri_domains: list,
        },
        permissions: McpUiPermissions {
            camera: true,
            microphone: true,
            geolocation: true,
            clipboard_write: true,
        },
        domain: Some(domain),
        prefers_border: Some(true),
    };
    let answer = serde_json::to_value(&result).unwrap();
    let text =
        OutgoingMessage::Response(ResponseFrame::success(&"\u{1}".repeat(256), &answer).unwrap())
            .to_wire_text()
            .unwrap();
    assert!(text.len() <= MAX_PAYLOAD_BYTES as usize, "{}", text.len());
}

#[test]
fn spec_workarea_035_the_schema_states_the_bounds_the_area_keeps() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../protocol/product/v1.json")).unwrap();
    for (shape, field, most) in [
        ("McpCallToolParams", "server", MAX_MCP_NAME_BYTES),
        ("McpCallToolParams", "tool", MAX_MCP_NAME_BYTES),
        ("McpReadResourceParams", "server", MAX_MCP_NAME_BYTES),
        ("McpReadResourceParams", "uri", MAX_UI_URI_BYTES),
        ("McpSendMessageParams", "server", MAX_MCP_NAME_BYTES),
        ("McpUpdateModelContextParams", "server", MAX_MCP_NAME_BYTES),
    ] {
        let said = &schema["$defs"][shape]["properties"][field]["x-utf8MaxBytes"];
        assert_eq!(said.as_u64(), Some(most as u64), "{shape}.{field}");
    }
}
