//! AGENT-021: a session closed while its usage read is pending stops waiting
//! on it at once, and its wait is dropped.
use super::*;
use crate::application::agent_execution::executions::ExecutionRequest;
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::application::agent_execution::traces::LocalTraceStore;
use crate::domain::agent_execution::prompts::{PromptText, UserMessage};
use crate::domain::agent_execution::tools::ToolCallUpdate;
use crate::infrastructure::acp::executions::usage_limit::UsageRead;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};

const AGENT: &str = r#"
import json, sys
def send(value):
    print(json.dumps({"jsonrpc": "2.0", **value}), flush=True)
for line in sys.stdin:
    message = json.loads(line)
    method = message.get("method")
    if method == "initialize":
        send({"id": message["id"], "result": {"protocolVersion": 1, "agentInfo": {"version": "fixture"}, "agentCapabilities": {"sessionCapabilities": {"resume": {}}}}})
    elif method == "session/new":
        send({"id": message["id"], "result": {"sessionId": "fixture-context"}})
    elif method == "session/prompt":
        send({"id": message["id"], "error": {"code": -32603, "message": "5-hour usage limit reached"}})
"#;

/// A usage read that never answers, and says when it started and when its
/// waiter dropped it.
#[derive(Default)]
struct Hanging {
    started: AtomicBool,
    dropped: Arc<AtomicBool>,
}
struct DropFlag(Arc<AtomicBool>);
impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}
impl UsageRead for Hanging {
    fn read(&self) -> Pin<Box<dyn Future<Output = Option<Value>> + Send + '_>> {
        self.started.store(true, Ordering::SeqCst);
        let flag = DropFlag(self.dropped.clone());
        Box::pin(async move {
            let _flag = flag;
            std::future::pending::<Option<Value>>().await
        })
    }
}

struct QuietAudit;
impl ExecutionAudit for QuietAudit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct LimitProfile {
    inner: TestAcpProfile,
    read: Arc<Hanging>,
}
impl AcpProfile for LimitProfile {
    fn steer_outlives_cancel(&self) -> bool {
        false
    }
    fn errors(&self) -> &'static dyn crate::infrastructure::acp::wire::ErrorReading {
        &crate::infrastructure::acp::vendors::antigravity::Antigravity
    }
    fn usage_port(&self) -> Option<Arc<dyn UsageRead>> {
        Some(self.read.clone())
    }
    fn validate_initialize(&self, value: &Value) -> Result<(), AgentError> {
        self.inner.validate_initialize(value)
    }
    fn new_session_params(
        &self,
        config: &AcpConfig,
        capabilities: &EffectiveCapabilities,
    ) -> Value {
        self.inner.new_session_params(config, capabilities)
    }
    fn session_configuration(&self, id: &str) -> Vec<Value> {
        self.inner.session_configuration(id)
    }
    fn verify_session(
        &self,
        value: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        self.inner.verify_session(value, capabilities, configured)
    }
    fn verify_update(
        &self,
        kind: &str,
        value: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        self.inner
            .verify_update(kind, value, capabilities, configured)
    }
    fn validate_execution(
        &self,
        request: &ExecutionRequest,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        self.inner.validate_execution(request, capabilities)
    }
    fn begin_execution(&mut self) {
        self.inner.begin_execution()
    }
    fn tool_call(&mut self, value: &Value) -> Result<ToolCallUpdate, AgentError> {
        self.inner.tool_call(value)
    }
    fn permission_input(&self, request: &Value) -> Result<ToolReviewInput, AgentError> {
        self.inner.permission_input(request)
    }
}

#[tokio::test]
async fn a_close_during_the_usage_read_drops_the_wait_at_once() {
    let (root, mut config, capabilities) = profile_setup();
    let script = root.path().join("limit_agent.py");
    std::fs::write(&script, AGENT).unwrap();
    config.arguments = vec![script.into_os_string()];
    let clock = manual_clock(&mut config);
    let grace = config.shutdown_grace;
    let mut command = tokio::process::Command::new(config.executable.executable());
    command
        .args(&config.arguments)
        .env_clear()
        .current_dir(&config.workspace);
    let scope = ProcessScope::spawn(command).unwrap();
    let (commands, receiver) = mpsc::channel(16);
    let (close, close_receiver) = watch::channel(None);
    let (finished, _completion) = watch::channel(None);
    let (events, _stream) = EventQueueBudget::new().channel(16);
    let (ready, startup) = oneshot::channel();
    let (operations, _) = watch::channel(ProviderOperationCapabilities::default());
    let executable_use = config.executable.admit().unwrap();
    let recovery = Arc::new(ProcessCleanup::new(config.clone(), executable_use));
    let read = Arc::new(Hanging::default());
    let task = tokio::spawn(run(
        scope,
        LimitProfile {
            inner: TestAcpProfile {
                reject_startup: false,
                reject_session: false,
            },
            read: read.clone(),
        },
        config,
        capabilities,
        receiver,
        close_receiver,
        finished,
        events,
        ready,
        Arc::new(QuietAudit),
        None,
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        operations,
        PermissionAuthoritySource::default(),
        recovery,
        0,
        crate::application::agent_execution::executions::NativeHooksLaunchCause::Open,
        None,
        Some(Arc::new(Recorded)),
        Arc::new(AtomicBool::new(false)),
        LocalTraceStore::new(),
    ));
    startup.await.unwrap().unwrap();
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::ExecutionRequest(
            dispatched(
                ExecutionRequest {
                    execution_id: ExecutionId::new("run").unwrap(),
                    user_message: UserMessage::text_only(PromptText::new("go").unwrap()),
                    estimated_input_tokens: 1,
                    reserved_output_tokens: 10,
                },
                None,
            ),
            Arc::new(|| Ok(())),
            reply,
        ))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while !read.started.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the limit text starts the usage read");
    close.send_replace(Some(SessionCloseRequest::Explicit(
        ActionContext::new("owner", "test", "close").unwrap(),
    )));
    let reply = timeout(
        Duration::from_secs(5),
        clock.passing(|wait| wait.limit() == grace, result),
    )
    .await
    .expect("a close is not held by the pending usage read")
    .unwrap();
    assert!(read.dropped.load(Ordering::SeqCst));
    let ProviderExecutionReply::Finished(report) = reply else {
        panic!("the turn finishes")
    };
    let Some(Err(AgentError::UsageLimitReached(limit))) = report.provider_result() else {
        panic!("the turn keeps agy's limit: {:?}", report.provider_result())
    };
    assert_eq!(limit.resets_at_ms(), None);
    timeout(
        Duration::from_secs(5),
        clock.passing(|wait| wait.limit() == grace, task),
    )
    .await
    .unwrap()
    .unwrap();
}

struct Recorded;

impl crate::application::agent_execution::providers::ReportedVersion for Recorded {
    fn check(
        &self,
        reported: &str,
    ) -> Result<
        crate::application::agent_execution::providers::VersionFit,
        nessa_types::agents::runtimes::RuntimeRefusal,
    > {
        assert_eq!(reported, "1.5.25");
        Ok(crate::application::agent_execution::providers::VersionFit::Tested)
    }
}
