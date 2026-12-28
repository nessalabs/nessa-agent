use super::*;

pub const SHUTDOWN_GRACE: Duration = Duration::from_millis(100);

pub struct SessionHarness {
    pub root: TempDir,
    pub opened: OpenedProviderSession,
    pub clock: Option<Arc<ManualClock>>,
}

impl SessionHarness {
    pub async fn open(root: TempDir, provider: &dyn AgentProvider) -> Self {
        let opened = provider
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap();
        Self {
            root,
            opened,
            clock: None,
        }
    }

    pub async fn open_on_clock(
        root: TempDir,
        provider: &dyn AgentProvider,
        clock: Arc<ManualClock>,
    ) -> Self {
        let opened = provider
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .unwrap();
        Self {
            root,
            opened,
            clock: Some(clock),
        }
    }

    pub async fn open_claude(mode: &str, capacity: usize) -> Self {
        let (root, binding) = test_acp_binding(mode, capacity);
        Self::open(root, &binding).await
    }

    pub async fn open_claude_with_audit(
        mode: &str,
        capacity: usize,
        audit: Arc<RecordingAudit>,
    ) -> Self {
        let (root, binding) = test_acp_binding_with_audit(mode, capacity, audit);
        Self::open(root, &binding).await
    }

    pub async fn open_claude_on_clock(
        mode: &str,
        audit: Arc<RecordingAudit>,
        execution_timeout: Option<Duration>,
    ) -> Self {
        let (root, binding, clock) = test_acp_binding_on_clock(mode, audit, execution_timeout);
        Self::open_on_clock(root, &binding, clock).await
    }

    pub fn session(&self) -> &ProviderSession {
        &self.opened.session
    }

    pub fn clock(&self) -> &Arc<ManualClock> {
        self.clock.as_ref().expect("harness was opened on a clock")
    }

    pub async fn start(
        &self,
        text: &str,
    ) -> tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>> {
        start(&self.opened, text).await
    }

    pub async fn next(&mut self) -> ExecutionUpdate {
        next(&mut self.opened).await
    }

    pub async fn close(self) {
        self.close_report().await.into_result().unwrap();
    }

    pub async fn close_report(self) -> CleanupReport {
        close_session_report(&self.root, &self.opened, self.clock.as_deref()).await
    }

    pub async fn close_and_wait_until_gone(self) -> CleanupReport {
        let report = self
            .opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await;
        wait_until_gone(&self.root, "pid").await;
        report
    }
}

pub async fn close_session_report(
    root: &TempDir,
    opened: &OpenedProviderSession,
    clock: Option<&ManualClock>,
) -> CleanupReport {
    let closing = opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    let report = match clock {
        Some(clock) => promptly(clock.passing(a_grace, closing)).await,
        None => closing.await,
    };
    assert_gone(root, "pid");
    report
}

pub async fn attached_agent(
    provider: Arc<dyn AgentProvider>,
    manager: SessionManager,
) -> Result<Agent, AgentError> {
    let agent = Agent::prepare(provider, manager, Arc::new(AcceptingLifecycleAudit))
        .await
        .map_err(|error| error.cause().clone())?;
    let authorization =
        agent.authorize_attachment(AttachmentRequest::CallerRequested(close_action()))?;
    agent.start_attachment(authorization)?.wait().await?;
    Ok(agent)
}

pub async fn attach_agent(agent: &Agent, request: AttachmentRequest) -> Result<(), AgentError> {
    let authorization = agent.authorize_attachment(request)?;
    agent.start_attachment(authorization)?.wait().await
}

pub fn manual_clock(config: &mut AcpConfig) -> Arc<ManualClock> {
    let clock = Arc::new(ManualClock::default());
    config.clock = clock.clone();
    clock
}

pub async fn promptly<T>(operation: impl std::future::Future<Output = T>) -> T {
    timeout(Duration::from_secs(10), operation)
        .await
        .expect("it waited for a deadline the clock never reached")
}

pub fn grace_of(config: &AcpConfig) -> impl Fn(&Wait) -> bool {
    let grace = config.shutdown_grace;
    move |wait| wait.limit() == grace
}

pub fn a_grace(wait: &Wait) -> bool {
    wait.limit() == SHUTDOWN_GRACE
}

pub fn close_action() -> ActionContext {
    ActionContext::new("fixture-host", "fixture-tests", "close-session").unwrap()
}

pub fn prompt(text: &str) -> ExecutionRequest {
    ExecutionRequest {
        execution_id: ExecutionId::new(text).unwrap(),
        user_message: UserMessage::text_only(PromptText::new(text).unwrap()),
        estimated_input_tokens: 10,
        reserved_output_tokens: 100,
    }
}

pub async fn start(
    opened: &OpenedProviderSession,
    text: &str,
) -> tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>> {
    let session = opened.session.clone();
    let input = prompt(text);
    tokio::spawn(async move {
        session
            .execute(input, Arc::new(|| Ok(())))
            .await
            .into_result()
    })
}

pub async fn next(opened: &mut OpenedProviderSession) -> ExecutionUpdate {
    timeout(Duration::from_secs(3), opened.events.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_update()
}

pub fn assert_gone(root: &TempDir, file: &str) {
    let pid: i32 = std::fs::read_to_string(root.path().join(file))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        -1,
        "fixture process {pid} survived"
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

pub fn attribution() -> ApprovalAttribution {
    ApprovalAttribution::new(
        ActionContext::new("nessa.binding-fixture", "nessa.cli", "fixture-answer").unwrap(),
        ApprovalBasis::Mode(ApprovalModeSnapshot::new("fixture-file-policy", "1").unwrap()),
    )
}

pub async fn next_after_restore(opened: &mut OpenedProviderSession) -> ExecutionUpdate {
    timeout(Duration::from_secs(3), async {
        loop {
            if let Some(event) = opened
                .events
                .next()
                .await
                .map_err(|failure| failure.into_error())
                .unwrap()
            {
                return event.into_update();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

static PROCESS_TEST_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub async fn process_test_slot() -> tokio::sync::SemaphorePermit<'static> {
    PROCESS_TEST_SLOTS.acquire().await.unwrap()
}

pub async fn wait_for_file(root: &TempDir, file: &str) {
    timeout(Duration::from_secs(10), async {
        while !root.path().join(file).exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture did not publish its startup marker");
}

pub async fn wait_until_gone(root: &TempDir, file: &str) {
    let pid: i32 = std::fs::read_to_string(root.path().join(file))
        .unwrap()
        .parse()
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while unsafe { libc::kill(pid, 0) } == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture process was not reaped");
    assert_gone(root, file);
}

#[derive(Clone, Default)]
pub struct CapturedLog(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for CapturedLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl CapturedLog {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    pub fn install(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        tracing::subscriber::set_default(
            tracing_subscriber::fmt()
                .without_time()
                .with_ansi(false)
                .with_writer(move || writer.clone())
                .finish(),
        )
    }
}
