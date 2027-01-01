use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;

use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, ConversationCaller, ConversationFuture,
    ConversationLimits, ConversationService, ConversationWiring, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
use nessa_conversation::domain::{ProjectTool, ToolWay};
use nessa_conversation_core::ConversationId;
use nessa_conversation_stores::conversation_test_support::{
    fixture_with_wiring, RecordingSettingsAudit,
};
use nessa_conversation_stores::infrastructure::LocalChannelStore;
use nessa_gateway_services::ServiceTools;
use nessa_mcp_servers::application::BuiltInServer;
use serde_json::{json, Value};
use tokio::sync::{oneshot, watch};

struct ThisPath;

#[async_trait::async_trait]
impl LaunchSearchPath for ThisPath {
    async fn search_path(&self) -> Option<OsString> {
        std::env::var_os("PATH")
    }
}

fn person(action_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".to_owned(),
        action_id: action_id.to_owned(),
        person: None,
    }
}

struct Allowed;

impl AgentToolAudit for Allowed {
    fn record(&self, _: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct Chat {
    chats: ConversationService,
    tools: Arc<ServiceTools>,
    session: SessionId,
    _release: oneshot::Sender<()>,
    _folder: tempfile::TempDir,
}

impl Chat {
    async fn at_work(is_readable: bool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let kept = LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap();
        let wiring = ConversationWiring {
            tools: is_readable.then(|| Arc::new(kept) as _),
            agent_tool_audit: Some(Arc::new(Allowed)),
            settings_audit: Some(Arc::new(RecordingSettingsAudit::default())),
            ..Default::default()
        };
        let (chats, provider, ..) = fixture_with_wiring(ConversationLimits::default(), wiring);
        let services = nessa_services_host::open(&root, Vec::new(), Arc::new(ThisPath)).await;
        let tools = ServiceTools::new(services.unwrap());
        tools.attach(chats.clone());
        let id = "00000000-0000-4000-8000-000000000001";
        let chat = ConversationId::new(id).unwrap();
        let open = chats.create(
            chat.clone(),
            person("open"),
            RequestedConversation::default(),
        );
        open.await.unwrap();
        let (release, gate) = oneshot::channel();
        *provider.execution_gate.lock().unwrap() = Some(gate);
        let message = SubmittedMessage {
            text: "start it".to_owned(),
            ..SubmittedMessage::default()
        };
        let started = provider.execution_started.notified();
        chats
            .submit(
                chat.clone(),
                person("turn"),
                "turn".to_owned(),
                message,
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let started = tokio::time::timeout(Duration::from_secs(30), started).await;
        assert!(started.is_ok(), "the turn never started");
        let runs =
            tokio::time::timeout(Duration::from_secs(30), until_it_runs(&chats, &chat)).await;
        assert!(runs.is_ok(), "the turn never ran");
        Self {
            chats,
            tools,
            session: SessionId::new(id).unwrap(),
            _release: release,
            _folder: folder,
        }
    }

    async fn turns_off(&self, tool: ProjectTool) {
        let off = Some(ToolWay::Off);
        let by = person("off");
        let set = self.chats.set_tool_way(&by, None, tool, off);
        set.await.unwrap();
    }

    async fn told(&self) -> Vec<Value> {
        self.tools.offered(&self.session).await
    }

    async fn call(&self, tool: &str, arguments: Value) -> Value {
        let (_stop, stopped) = watch::channel(false);
        let (call, tool) = (format!("call-{tool}"), tool.to_owned());
        let answer = self
            .tools
            .call(&self.session, call, tool, arguments, stopped);
        answer.await.result
    }
}

async fn until_it_runs(chats: &ConversationService, chat: &ConversationId) {
    for look in 0.. {
        let (_stop, stopped) = watch::channel(false);
        let call = format!("look-{look}");
        let names = AgentToolRequest {
            logical: call.clone(),
            command: call.clone(),
        };
        let label = "services.probe".to_owned();
        let admitted = chats.admit_agent_tool(chat.clone(), call, label, None, names, stopped);
        if admitted.await.is_ok() {
            return;
        }
        tokio::task::yield_now().await;
    }
}

fn said(answer: &Value) -> &str {
    answer["content"][0]["text"].as_str().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_projtools_004_services_that_are_off_are_not_told_and_not_started() {
    let chat = Chat::at_work(true).await;
    assert_eq!(chat.told().await, chat.tools.tools());

    chat.turns_off(ProjectTool::Api).await;
    let told = chat.told().await;
    assert_eq!(told.len(), chat.tools.tools().len());
    assert!(!told[0].to_string().contains(".http"));

    chat.turns_off(ProjectTool::Services).await;
    assert!(chat.told().await.is_empty());
    let start = json!({"name": "web", "command": "exec sleep 60"});
    let refused = chat.call("start", start).await;
    assert_eq!(refused["isError"], true);
    assert!(said(&refused).starts_with("The person turned Services off here"));
    let listed = chat.call("list", json!({})).await;
    assert_eq!(listed["structuredContent"], json!({"services": []}));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_projtools_004_a_choice_that_cannot_be_read_is_told_and_refused() {
    let chat = Chat::at_work(false).await;
    assert_eq!(chat.told().await, chat.tools.tools());
    let start = json!({"name": "web", "command": "exec sleep 60"});
    let refused = chat.call("start", start).await;
    assert_eq!(said(&refused), "Services are unavailable for this call.");
}
