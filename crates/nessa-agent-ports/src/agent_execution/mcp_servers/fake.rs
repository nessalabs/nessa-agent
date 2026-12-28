//! An MCP client in memory, for testing a caller of the ports without a
//! server, a process or a socket. The shared port tests hold it to the same
//! answers as the real client (`nessa-mcp-client/tests/mcp/port.rs`).
use super::{
    configuration_problem, CallGate, GrantedSession, ListedPages, McpConfigured, McpDeclaredUis,
    McpError, McpInput, McpOnceOpener, McpOpener, McpOutput, McpOverStreams, McpOwner,
    McpServerLaunch, McpServerSet, McpSessionCalls, OpenMcpSession, RemoteMcpServer,
    REFUSED_BY_GATE, REQUEST_TIMEOUT,
};
use crate::clock::{within, Clock};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::{ListedTool, ToolUi, UiResource, UiResourceUri};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, Weak,
    },
    time::Duration,
};
use tokio::{io::AsyncReadExt, sync::watch};

/// What a fake server does when one of its tools is called.
#[derive(Clone, Debug)]
pub enum FakeAnswer {
    /// Answers with this `CallToolResult`.
    Says(Value),
    /// Answers with the call's arguments as `structuredContent`.
    Echoes,
    /// The call fails with this, and the session stays open.
    Fails(McpError),
    /// Never answers.
    Never,
    /// The session ends during the call, with this.
    Ends(McpError),
}

/// A server the fake client can open.
#[derive(Clone, Debug, Default)]
pub struct FakeMcpServer {
    /// The tools it lists, one page.
    pub tools: Vec<ListedTool>,
    /// What each tool does. A tool not here is refused as unknown.
    pub answers: BTreeMap<String, FakeAnswer>,
    /// The MCP Apps it serves.
    pub apps: Vec<UiResource>,
}

/// An in-memory client over the servers it was given by name.
#[derive(Clone)]
pub struct FakeMcpServers {
    inner: Arc<Fake>,
}

struct Fake {
    clock: Arc<dyn Clock>,
    servers: BTreeMap<String, FakeMcpServer>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    launches: Vec<McpServerLaunch>,
    remotes: Vec<RemoteMcpServer>,
    stopped: bool,
    sessions: Vec<Weak<FakeSession>>,
    waiting: usize,
    cancelled: Vec<String>,
}

struct FakeSession {
    fake: Arc<Fake>,
    name: String,
    conversation: Option<SessionId>,
    gate: Option<Arc<dyn CallGate>>,
    /// Whether the list made when the session opened succeeded.
    listed: AtomicBool,
    ended: watch::Sender<Option<McpError>>,
}

/// The one handle to a session; dropping it ends the session.
struct Handle(Arc<FakeSession>);
impl Drop for Handle {
    fn drop(&mut self) {
        self.0.end(McpError::Closed);
    }
}

/// A call the server has and hasn't answered.
struct Waiting<'a> {
    fake: &'a Fake,
    tool: &'a str,
    answered: bool,
}
impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut state = self.fake.state();
        state.waiting -= 1;
        if !self.answered {
            state.cancelled.push(self.tool.to_owned());
        }
    }
}

impl Fake {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("fake MCP client")
    }
}

impl FakeMcpServers {
    /// A client that can open `servers`, with none configured yet and
    /// deadlines on `clock`.
    pub fn new(
        servers: impl IntoIterator<Item = (String, FakeMcpServer)>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            inner: Arc::new(Fake {
                clock,
                servers: servers.into_iter().collect(),
                state: Mutex::default(),
            }),
        }
    }

    /// The tools whose calls ended without an answer, in the order the
    /// servers were told so.
    pub fn cancelled(&self) -> Vec<String> {
        self.inner.state().cancelled.clone()
    }

    /// How many calls the servers have and haven't answered.
    pub fn waiting(&self) -> usize {
        self.inner.state().waiting
    }

    /// How many sessions are open.
    pub fn open(&self) -> usize {
        self.sessions().len()
    }

    /// End every session and refuse every later opening and replacement.
    pub fn stop(&self) {
        self.inner.state().stopped = true;
        for session in self.sessions() {
            session.end(McpError::Stopped);
        }
    }

    fn sessions(&self) -> Vec<Arc<FakeSession>> {
        let sessions: Vec<_> = {
            let state = self.inner.state();
            state.sessions.iter().filter_map(Weak::upgrade).collect()
        };
        sessions
            .into_iter()
            .filter(|session| session.ended.borrow().is_none())
            .collect()
    }

    fn newest(&self, session: &SessionId, server: &str) -> Result<Arc<FakeSession>, McpError> {
        self.sessions()
            .into_iter()
            .rev()
            .find(|each| each.name == server && each.conversation.as_ref() == Some(session))
            .ok_or(McpError::NoSession)
    }

    async fn begin(
        &self,
        name: &str,
        owner: Option<McpOwner>,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        let register = || {
            let session = Arc::new(FakeSession {
                fake: self.inner.clone(),
                name: name.to_owned(),
                conversation: owner.as_ref().map(|owner| owner.session().clone()),
                gate: owner.as_ref().and_then(McpOwner::gate),
                listed: AtomicBool::new(false),
                ended: watch::Sender::new(None),
            });
            self.inner.state().sessions.push(Arc::downgrade(&session));
            session
        };
        if self.inner.state().stopped {
            return Err(McpError::Stopped);
        }
        if !self.inner.servers.contains_key(name) {
            return Err(McpError::Start(format!("the fake has no server {name}")));
        }
        let session = match &owner {
            Some(owner) => owner.admit(register)?,
            None => register(),
        };
        let handle = Handle(session);
        let admitted = handle.0.while_open("tools/list", async { Ok(()) }).await;
        handle.0.listed.store(admitted.is_ok(), Ordering::SeqCst);
        Ok(Box::new(handle))
    }
}

impl GrantedSession for FakeSession {
    fn grant_revoked(self: Arc<Self>) {
        self.end(McpError::Closed);
    }
}

impl FakeSession {
    fn end(&self, cause: McpError) {
        self.ended.send_if_modified(|ended| {
            let first = ended.is_none();
            if first {
                *ended = Some(cause);
            }
            first
        });
    }

    async fn ended(&self) -> McpError {
        let mut ended = self.ended.subscribe();
        let cause = ended.wait_for(Option::is_some).await;
        cause
            .ok()
            .and_then(|cause| (*cause).clone())
            .unwrap_or(McpError::Closed)
    }

    /// The tools as the list made at the opening gave them; none when it failed.
    fn listed(&self) -> &[ListedTool] {
        match self.listed.load(Ordering::SeqCst) {
            true => &self.server().tools,
            false => &[],
        }
    }

    fn server(&self) -> &FakeMcpServer {
        &self.fake.servers[&self.name]
    }

    /// `asked` as the request `method`, once the owner's gate admits it and
    /// unless the session has ended or ends first.
    async fn while_open<T>(
        &self,
        method: &str,
        asked: impl Future<Output = Result<T, McpError>>,
    ) -> Result<T, McpError> {
        let asked = async {
            if let Some(gate) = &self.gate {
                let admitted = gate.admit(method).await;
                admitted.map_err(|message| McpError::Remote {
                    code: REFUSED_BY_GATE,
                    message,
                })?;
            }
            asked.await
        };
        tokio::select! {
            biased;
            cause = self.ended() => Err(cause),
            answer = asked => answer,
        }
    }

    async fn call(
        &self,
        tool: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        if let Some(cause) = self.ended.borrow().clone() {
            return Err(cause);
        }
        let deadline = self.fake.clock.now() + timeout;
        let asked = async {
            self.fake.state().waiting += 1;
            let mut waiting = Waiting {
                fake: &self.fake,
                tool,
                answered: false,
            };
            let answer = match self.server().answers.get(tool) {
                None => Err(McpError::Remote {
                    code: -32602,
                    message: format!("Unknown tool: {tool}"),
                }),
                Some(FakeAnswer::Says(answer)) => Ok(answer.clone()),
                Some(FakeAnswer::Echoes) => {
                    Ok(json!({ "content": [], "structuredContent": arguments }))
                }
                Some(FakeAnswer::Fails(error)) => Err(error.clone()),
                Some(FakeAnswer::Never) => std::future::pending().await,
                Some(FakeAnswer::Ends(cause)) => {
                    waiting.answered = true;
                    self.end(cause.clone());
                    std::future::pending().await
                }
            };
            waiting.answered = true;
            answer
        };
        within(
            &*self.fake.clock,
            deadline,
            self.while_open("tools/call", asked),
        )
        .await
        .unwrap_or(Err(McpError::Timeout))
    }

    async fn read(&self, uri: &UiResourceUri, timeout: Duration) -> Result<UiResource, McpError> {
        let deadline = self.fake.clock.now() + timeout;
        let found = self.server().apps.iter().find(|app| app.uri() == uri);
        let asked = async {
            found.cloned().ok_or_else(|| McpError::Remote {
                code: -32002,
                message: "Resource not found".into(),
            })
        };
        within(
            &*self.fake.clock,
            deadline,
            self.while_open("resources/read", asked),
        )
        .await
        .unwrap_or(Err(McpError::Timeout))
    }
}

impl McpConfigured for FakeMcpServers {
    fn configured(&self) -> Vec<McpServerLaunch> {
        self.inner.state().launches.clone()
    }
    fn configured_remotes(&self) -> Vec<RemoteMcpServer> {
        self.inner.state().remotes.clone()
    }
}

impl McpServerSet for FakeMcpServers {
    fn replace_all(
        &self,
        mut servers: Vec<McpServerLaunch>,
        mut remotes: Vec<RemoteMcpServer>,
    ) -> Result<(), McpError> {
        if let Some(problem) = configuration_problem(&servers, &remotes) {
            return Err(McpError::InvalidConfiguration(problem));
        }
        servers.sort_by(|a, b| a.server.name.cmp(&b.server.name));
        remotes.sort_by(|a, b| a.name().cmp(b.name()));
        let mut state = self.inner.state();
        if state.stopped {
            return Err(McpError::Stopped);
        }
        state.launches = servers;
        state.remotes = remotes;
        Ok(())
    }
}

#[async_trait::async_trait]
impl McpOpener for FakeMcpServers {
    async fn open_as(
        &self,
        admitted: &McpServerLaunch,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        let configured = self.configured();
        let launch = configured
            .iter()
            .find(|launch| launch.server.name == admitted.server.name)
            .ok_or(McpError::NotConfigured)?;
        if launch != admitted {
            return Err(McpError::ConfigurationChanged);
        }
        self.begin(&admitted.server.name, Some(owner)).await
    }
    async fn open_remote_as(
        &self,
        admitted: &RemoteMcpServer,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        let configured = self.configured_remotes();
        let remote = configured
            .iter()
            .find(|remote| remote.name() == admitted.name())
            .ok_or(McpError::NotConfigured)?;
        if remote.id() != admitted.id() || remote.url() != admitted.url() {
            return Err(McpError::ConfigurationChanged);
        }
        self.begin(admitted.name(), Some(owner)).await
    }
}

#[async_trait::async_trait]
impl McpOnceOpener for FakeMcpServers {
    async fn open_once(
        &self,
        launch: &McpServerLaunch,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        if let Some(problem) = launch.problem() {
            return Err(McpError::InvalidConfiguration(problem));
        }
        self.begin(&launch.server.name, None).await
    }
    async fn open_remote_once(
        &self,
        remote: &RemoteMcpServer,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        self.begin(remote.name(), None).await
    }
}

/// The streams are dropped: the fake server named `server` answers instead.
#[async_trait::async_trait]
impl McpOverStreams for FakeMcpServers {
    async fn open_over(
        &self,
        server: &str,
        _output: McpInput<'static>,
        _input: McpOutput<'static>,
        _frame_limit: usize,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        self.begin(server, None).await
    }
}

impl McpDeclaredUis for FakeMcpServers {
    fn tool_ui(&self, session: &SessionId, call: &McpTool) -> Option<ToolUi> {
        let own = self.newest(session, call.server()).ok()?;
        ListedTool::ui_for(own.listed(), call).cloned()
    }
}

#[async_trait::async_trait]
impl McpSessionCalls for FakeMcpServers {
    fn listed_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
    ) -> Result<Option<ListedTool>, McpError> {
        let own = self.newest(session, server)?;
        Ok(ListedTool::named(own.listed(), name))
    }
    async fn call_tool(
        &self,
        session: &SessionId,
        server: &str,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        let own = self.newest(session, server)?;
        own.call(name, arguments, timeout).await
    }
    async fn read_app_resource(
        &self,
        session: &SessionId,
        server: &str,
        uri: &UiResourceUri,
        timeout: Duration,
    ) -> Result<UiResource, McpError> {
        self.newest(session, server)?.read(uri, timeout).await
    }
}

#[async_trait::async_trait]
impl OpenMcpSession for Handle {
    async fn list_tool_pages(&self, max_pages: usize) -> Result<ListedPages, McpError> {
        let tools = self.0.server().tools.clone();
        let more = max_pages == 0 && !tools.is_empty();
        self.0
            .while_open("tools/list", async move {
                Ok(ListedPages {
                    tools: if more { Vec::new() } else { tools },
                    more,
                })
            })
            .await
    }
    async fn read_ui_resource(&self, uri: &UiResourceUri) -> Result<UiResource, McpError> {
        self.0.read(uri, REQUEST_TIMEOUT).await
    }
    async fn call_tool(
        &self,
        name: &str,
        arguments: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, McpError> {
        self.0.call(name, arguments, timeout).await
    }
    async fn wait_initial_list(&self) {}
    /// Holds the session open until the harness closes its input or the
    /// session ends. Nothing the harness writes is answered.
    async fn serve(self: Box<Self>, mut input: McpInput<'_>, _output: McpOutput<'_>) {
        let mut ignored = Vec::new();
        tokio::select! {
            _ = input.read_to_end(&mut ignored) => {}
            _ = self.0.ended() => {}
        }
    }
    async fn close(&self) {
        self.0.end(McpError::Closed);
    }
}
