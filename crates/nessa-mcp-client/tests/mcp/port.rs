//! What every implementation of the MCP ports answers the same way: the fake a
//! caller is tested with, the client on a real process, and the client on a
//! real loopback HTTP server. Each test holds only the ports.
use super::http::{read_port, Loopback};
use crate::{
    Bearer, CallGate, McpDeclaredUis, McpError, McpOnceOpener, McpOpener, McpOverStreams, McpOwner,
    McpServerLaunch, McpServerSet, McpServers, McpSessionCalls, OpenMcpSession,
    RemoteAuthorization, RemoteMcpServer, REFUSED_BY_GATE,
};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_domain::mcp_apps::{
    ListedTool, ToolUi, UiCsp, UiPermissions, UiResource, UiResourceUri, UiVisibility,
};
use nessa_agent_ports::agent_execution::mcp_servers::fake::{
    FakeAnswer, FakeMcpServer, FakeMcpServers,
};
use nessa_agent_ports::agent_execution::mcp_servers::StdioMcpServer;
use nessa_agent_ports::clock::{manual::ManualClock, Clock, RuntimeClock};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    task::Poll,
    time::Duration,
};
use uuid::Uuid;

const SERVER: &str = "port";
const TOOLS: [&str; 8] = [
    "echo", "fail", "slow", "gone", "huge", "garbled", "told", "locked",
];
/// Long enough for any answer that comes.
const PATIENT: Duration = Duration::from_secs(20);
/// The page the server's `echo` is drawn in.
const PAGE: &str = "ui://port/page.html";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fake,
    Stdio,
    Http,
}

enum Target {
    Stdio(McpServerLaunch),
    Remote(RemoteMcpServer),
}

/// One implementation with the server configured.
struct World {
    kind: Kind,
    set: Arc<dyn McpServerSet>,
    opener: Arc<dyn McpOpener>,
    once: Arc<dyn McpOnceOpener>,
    over: Arc<dyn McpOverStreams>,
    uis: Arc<dyn McpDeclaredUis>,
    calls: Arc<dyn McpSessionCalls>,
    target: Target,
    fake: Option<FakeMcpServers>,
    _server: Option<HttpServer>,
}

struct HttpServer(Child);
impl Drop for HttpServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn script() -> String {
    format!(
        "{}/tests/mcp/fixtures/port_server.py",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn launch() -> McpServerLaunch {
    McpServerLaunch {
        server: StdioMcpServer {
            name: SERVER.into(),
            command: PathBuf::from("/usr/bin/python3"),
            args: vec![script()],
        },
        working_directory: std::env::temp_dir(),
        environment: BTreeMap::new(),
    }
}

fn page() -> UiResourceUri {
    UiResourceUri::new(PAGE).unwrap()
}

fn world<C>(kind: Kind, client: C, target: Target, server: Option<HttpServer>) -> World
where
    C: McpServerSet
        + McpOpener
        + McpOnceOpener
        + McpOverStreams
        + McpDeclaredUis
        + McpSessionCalls
        + 'static,
{
    let client = Arc::new(client);
    World {
        kind,
        set: client.clone(),
        opener: client.clone(),
        once: client.clone(),
        over: client.clone(),
        uis: client.clone(),
        calls: client,
        target,
        fake: None,
        _server: server,
    }
}

fn fake(clock: Arc<dyn Clock>) -> World {
    let answers = [
        ("echo", FakeAnswer::Echoes),
        (
            "fail",
            FakeAnswer::Fails(McpError::Remote {
                code: -32000,
                message: "the tool failed".into(),
            }),
        ),
        ("slow", FakeAnswer::Never),
        ("gone", FakeAnswer::Ends(McpError::ServerGone)),
        ("huge", FakeAnswer::Ends(McpError::TooLarge("a frame"))),
        (
            "garbled",
            FakeAnswer::Fails(McpError::Malformed("not an object".into())),
        ),
    ];
    let server = FakeMcpServer {
        tools: TOOLS
            .iter()
            .map(|name| {
                ListedTool::new(
                    McpTool::new(SERVER, *name).unwrap(),
                    ToolUi::new(
                        (*name == "echo").then(page),
                        UiVisibility::new(true, *name != "slow"),
                    ),
                )
            })
            .collect(),
        answers: answers
            .into_iter()
            .map(|(name, answer)| (name.to_owned(), answer))
            .collect(),
        apps: vec![UiResource::new(
            page(),
            "<p>page</p>".into(),
            UiCsp::default(),
            UiPermissions::default(),
            None,
            None,
        )
        .unwrap()],
    };
    let client = FakeMcpServers::new([(SERVER.to_owned(), server)], clock);
    World {
        fake: Some(client.clone()),
        ..world(Kind::Fake, client, Target::Stdio(launch()), None)
    }
}

fn stdio(clock: Arc<dyn Clock>) -> World {
    let client = McpServers::new(Vec::new(), clock).unwrap();
    world(Kind::Stdio, client, Target::Stdio(launch()), None)
}

fn http_with(authorization: Arc<dyn RemoteAuthorization>, clock: Arc<dyn Clock>) -> World {
    let mut child = Command::new("/usr/bin/python3")
        .args([script(), "--http".into()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("python http server");
    let port = read_port(child.stderr.take().unwrap());
    let client = McpServers::new(Vec::new(), clock).unwrap();
    client.set_remote_transport(Arc::new(Loopback), authorization);
    let url = format!("http://127.0.0.1:{port}/mcp");
    let remote = RemoteMcpServer::new(Uuid::from_u128(7), SERVER, &url).unwrap();
    world(
        Kind::Http,
        client,
        Target::Remote(remote),
        Some(HttpServer(child)),
    )
}

/// Every implementation, its server configured.
fn worlds() -> Vec<World> {
    worlds_on(Arc::new(RuntimeClock::new()))
}

/// The same, with every deadline on `clock`.
fn worlds_on(clock: Arc<dyn Clock>) -> Vec<World> {
    let worlds = vec![
        fake(clock.clone()),
        stdio(clock.clone()),
        http_with(Arc::new(crate::NoAuthorization), clock),
    ];
    for world in &worlds {
        world.configure();
    }
    worlds
}

fn conversation() -> SessionId {
    SessionId::new("conversation").unwrap()
}

impl World {
    fn configure(&self) {
        match &self.target {
            Target::Stdio(launch) => self.set.replace_all(vec![launch.clone()], Vec::new()),
            Target::Remote(remote) => self.set.replace_all(Vec::new(), vec![remote.clone()]),
        }
        .unwrap();
    }

    async fn try_open(&self, owner: McpOwner) -> Result<Box<dyn OpenMcpSession>, McpError> {
        match &self.target {
            Target::Stdio(launch) => self.opener.open_as(launch, owner).await,
            Target::Remote(remote) => self.opener.open_remote_as(remote, owner).await,
        }
    }

    async fn open(&self) -> (Box<dyn OpenMcpSession>, McpOwner) {
        let owner = McpOwner::new(conversation());
        let session = self.try_open(owner.clone()).await;
        let session = session.unwrap_or_else(|error| panic!("{:?}: {error}", self.kind));
        session.wait_initial_list().await;
        (session, owner)
    }

    /// Wait until the server has had `slow` calls of that tool and been told
    /// that `cancelled` of them are cancelled.
    async fn told(&self, session: &dyn OpenMcpSession, slow: usize, cancelled: usize) {
        let clock = RuntimeClock::new();
        let deadline = clock.now() + PATIENT;
        loop {
            let (had, told) = match &self.fake {
                Some(fake) => {
                    let told = fake.cancelled();
                    (fake.waiting() + told.len(), told)
                }
                None => {
                    let answer = session.call_tool("told", None, PATIENT).await.unwrap();
                    let said = &answer["structuredContent"];
                    let told: Vec<String> =
                        serde_json::from_value(said["cancelled"].clone()).unwrap();
                    (said["slow"].as_u64().unwrap() as usize, told)
                }
            };
            assert!(told.iter().all(|tool| tool == "slow"), "{told:?}");
            if (had, told.len()) == (slow, cancelled) {
                return;
            }
            let (kind, told) = (self.kind, told.len());
            assert!(clock.now() < deadline, "{kind:?}: {had} had, {told} told");
            clock
                .sleep_until(clock.now() + Duration::from_millis(5))
                .await;
        }
    }
}

async fn echoes(session: &dyn OpenMcpSession, kind: Kind) {
    let said = json!({ "text": "hello" });
    let answer = session.call_tool("echo", Some(said.clone()), PATIENT).await;
    assert_eq!(answer.unwrap()["structuredContent"], said, "{kind:?}");
}

#[tokio::test]
async fn spec_mcpport_001_lists_and_calls() {
    for world in worlds() {
        let kind = world.kind;
        let (session, _owner) = world.open().await;
        let pages = session.list_tool_pages(8).await.unwrap();
        let names: Vec<_> = pages.tools.iter().map(|each| each.tool().tool()).collect();
        assert_eq!((names, pages.more), (TOOLS.to_vec(), false), "{kind:?}");
        echoes(session.as_ref(), kind).await;

        let listed = world.calls.listed_tool(&conversation(), SERVER, "echo");
        assert_eq!(listed.unwrap().unwrap().tool().tool(), "echo", "{kind:?}");
        let arguments = Some(json!({ "from": "app" }));
        let answer = world
            .calls
            .call_tool(&conversation(), SERVER, "echo", arguments, PATIENT)
            .await;
        assert_eq!(answer.unwrap()["structuredContent"]["from"], "app");
        let stranger = SessionId::new("another").unwrap();
        let refused = world
            .calls
            .call_tool(&stranger, SERVER, "echo", None, PATIENT)
            .await;
        assert_eq!(refused, Err(McpError::NoSession), "{kind:?}");

        session.close().await;
        let closed = session.call_tool("echo", None, PATIENT).await;
        assert_eq!(closed, Err(McpError::Closed), "{kind:?}");
    }
}

#[tokio::test]
async fn an_app_reads_and_is_shown_what_the_server_declared() {
    for world in worlds() {
        let kind = world.kind;
        let (session, _owner) = world.open().await;
        let read = session.read_ui_resource(&page()).await.unwrap();
        assert_eq!(read.html(), "<p>page</p>", "{kind:?}");
        let read = world
            .calls
            .read_app_resource(&conversation(), SERVER, &page(), PATIENT)
            .await;
        assert_eq!(read.unwrap().html(), "<p>page</p>", "{kind:?}");
        let missing = UiResourceUri::new("ui://port/none.html").unwrap();
        let refused = session.read_ui_resource(&missing).await.unwrap_err();
        assert!(
            matches!(refused, McpError::Remote { code: -32002, .. }),
            "{kind:?}: {refused:?}"
        );

        let named = |name| McpTool::new(SERVER, name).unwrap();
        let ui = world.uis.tool_ui(&conversation(), &named("echo")).unwrap();
        assert_eq!(ui.resource_uri(), Some(&page()), "{kind:?}");
        assert_eq!(world.uis.tool_ui(&conversation(), &named("none")), None);
        let slow = world.calls.listed_tool(&conversation(), SERVER, "slow");
        assert!(!slow.unwrap().unwrap().ui().visibility().app(), "{kind:?}");
    }
}

/// Opened outside any conversation, configured or not, and reached by none.
#[tokio::test]
async fn a_session_opened_once_answers_the_same() {
    for world in worlds() {
        let kind = world.kind;
        world.set.replace_all(Vec::new(), Vec::new()).unwrap();
        assert!(world.set.configured().is_empty() && world.set.configured_remotes().is_empty());
        let session = match &world.target {
            Target::Stdio(launch) => world.once.open_once(launch).await,
            Target::Remote(remote) => world.once.open_remote_once(remote).await,
        }
        .unwrap();
        echoes(session.as_ref(), kind).await;
        let refused = world.calls.listed_tool(&conversation(), SERVER, "echo");
        assert_eq!(refused, Err(McpError::NoSession), "{kind:?}");
    }
}

/// On a program its caller started: the fake and the client, which has one way
/// to do it whatever its servers' transport.
#[tokio::test]
async fn a_session_over_its_callers_streams_answers_the_same() {
    let clock = || Arc::new(RuntimeClock::new());
    for world in [fake(clock()), stdio(clock())] {
        let kind = world.kind;
        let mut child = tokio::process::Command::new("/usr/bin/python3")
            .arg(script())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let output = Box::new(child.stdout.take().unwrap());
        let input = Box::new(child.stdin.take().unwrap());
        let session = world.over.open_over(SERVER, output, input, 1 << 20).await;
        let session = session.unwrap();
        echoes(session.as_ref(), kind).await;
        let error = session.call_tool("huge", None, PATIENT).await.unwrap_err();
        assert!(
            matches!(error, McpError::TooLarge(_)),
            "{kind:?}: {error:?}"
        );
        drop(session);
        assert!(child.wait().await.unwrap().success(), "{kind:?}");
    }
}

#[tokio::test]
async fn serving_ends_with_the_harness_and_with_the_grant() {
    for world in worlds() {
        let kind = world.kind;
        let (session, _owner) = world.open().await;
        session
            .serve(Box::new(tokio::io::empty()), Box::new(tokio::io::sink()))
            .await;
        let refused = world.calls.listed_tool(&conversation(), SERVER, "echo");
        assert_eq!(refused, Err(McpError::NoSession), "{kind:?}");

        let (session, owner) = world.open().await;
        let (_harness, input) = tokio::io::duplex(64);
        let serving = session.serve(Box::new(input), Box::new(tokio::io::sink()));
        tokio::join!(biased; serving, async { owner.revoke() });
    }
}

/// Refuses the named request until it is opened.
struct Shut(&'static str, AtomicBool);
#[async_trait]
impl CallGate for Shut {
    async fn admit(&self, method: &str) -> Result<(), String> {
        let open = self.1.load(Ordering::SeqCst) || method != self.0;
        open.then_some(()).ok_or_else(|| "not allowed".into())
    }
}

#[tokio::test]
async fn spec_mcpport_010_gated_calls() {
    for world in worlds() {
        let gate = Arc::new(Shut("tools/call", AtomicBool::new(false)));
        let owner = McpOwner::new(conversation()).gated(gate.clone());
        let session = world.try_open(owner).await.unwrap();
        let expected = Err(McpError::Remote {
            code: REFUSED_BY_GATE,
            message: "not allowed".into(),
        });
        let refused = session.call_tool("slow", None, PATIENT).await;
        assert_eq!(refused, expected, "{:?}", world.kind);
        let refused = world
            .calls
            .call_tool(&conversation(), SERVER, "slow", None, PATIENT)
            .await;
        assert_eq!(refused, expected, "{:?}", world.kind);
        gate.1.store(true, Ordering::SeqCst);
        world.told(session.as_ref(), 0, 0).await;
        echoes(session.as_ref(), world.kind).await;
    }
}

/// A list the gate refused is no list: an app is told of no tool.
#[tokio::test]
async fn a_refused_list_declares_nothing() {
    for world in worlds() {
        let gate = Arc::new(Shut("tools/list", AtomicBool::new(false)));
        let owner = McpOwner::new(conversation()).gated(gate);
        let session = world.try_open(owner).await.unwrap();
        session.wait_initial_list().await;
        let listed = world.calls.listed_tool(&conversation(), SERVER, "echo");
        assert_eq!(listed, Ok(None), "{:?}", world.kind);
        let echo = McpTool::new(SERVER, "echo").unwrap();
        assert_eq!(world.uis.tool_ui(&conversation(), &echo), None);
        echoes(session.as_ref(), world.kind).await;
    }
}

/// The dependency half; `scripts/architecture/mcp-client-names.mjs` holds the
/// source half.
#[test]
fn spec_mcpport_009_only_composition() {
    let crates = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    let mut packages: Vec<_> = std::fs::read_dir(&crates)
        .unwrap()
        .map(|each| each.unwrap().path())
        .collect();
    packages.push(crates.join("../src-tauri"));
    let mut naming = Vec::new();
    for each in packages {
        let Ok(manifest) = std::fs::read_to_string(each.join("Cargo.toml")) else {
            continue;
        };
        let for_tests_only = manifest
            .split_once("test-support = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .is_some_and(|(feature, _)| feature.contains("\"dep:nessa-mcp-client\""))
            && manifest.matches("dep:nessa-mcp-client").count() == 1;
        let mut section = "";
        for line in manifest.lines() {
            if line.starts_with('[') {
                section = line;
            }
            let named = line.contains("nessa-mcp-client") || section.contains("nessa-mcp-client");
            let optional = for_tests_only && line.contains("optional = true");
            let shipped = section.contains("dependencies") && !section.contains("dev-dependencies");
            if named && shipped && !optional {
                naming.push(each.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    naming.retain(|name| name != "nessa-server");
    assert_eq!(naming, ["nessa-sdk"]);
}

#[tokio::test]
async fn spec_mcpport_001_server_error() {
    for world in worlds() {
        let (session, _owner) = world.open().await;
        let error = session.call_tool("fail", None, PATIENT).await.unwrap_err();
        let expected = McpError::Remote {
            code: -32000,
            message: "the tool failed".into(),
        };
        assert_eq!(error, expected, "{:?}", world.kind);
        echoes(session.as_ref(), world.kind).await;
    }
}

#[tokio::test]
async fn spec_mcpport_002_slow_server() {
    let clock = Arc::new(ManualClock::at_unix_ms(0));
    for world in worlds_on(clock.clone()) {
        let (session, _owner) = world.open().await;
        let timeout = Duration::from_secs(5);
        let (answer, ()) = tokio::join!(session.call_tool("slow", None, timeout), async {
            world.told(session.as_ref(), 1, 0).await;
            clock.advance(timeout);
        });
        assert_eq!(answer, Err(McpError::Timeout), "{:?}", world.kind);
        world.told(session.as_ref(), 1, 1).await;
        echoes(session.as_ref(), world.kind).await;
    }
}

#[tokio::test]
async fn spec_mcpport_003_closed_mid_call() {
    for world in worlds() {
        let (session, _owner) = world.open().await;
        let error = session.call_tool("gone", None, PATIENT).await.unwrap_err();
        let expected = match world.kind {
            Kind::Fake | Kind::Stdio => McpError::ServerGone,
            Kind::Http => McpError::Unconfirmed,
        };
        assert_eq!(error, expected, "{:?}", world.kind);
    }
}

#[tokio::test]
async fn spec_mcpport_004_oversized() {
    for world in worlds() {
        let (session, _owner) = world.open().await;
        let error = session.call_tool("huge", None, PATIENT).await.unwrap_err();
        let refused = matches!(error, McpError::TooLarge(_));
        assert!(refused, "{:?}: {error:?}", world.kind);
    }
}

#[tokio::test]
async fn spec_mcpport_004_malformed() {
    for world in worlds() {
        let (session, _owner) = world.open().await;
        let answer = session.call_tool("garbled", None, PATIENT).await;
        let refused = matches!(answer, Err(McpError::Malformed(_)));
        assert!(refused, "{:?}: {answer:?}", world.kind);
        echoes(session.as_ref(), world.kind).await;
    }
}

/// Gives `stale` until it is rejected, then what `after` says.
struct Owner {
    after: Option<&'static str>,
    asked: Mutex<Vec<&'static str>>,
}
#[async_trait]
impl RemoteAuthorization for Owner {
    async fn bearer(&self, _: Uuid) -> Result<Option<Bearer>, McpError> {
        self.asked.lock().unwrap().push("bearer");
        Ok(Some(Bearer::new("stale", 1)))
    }
    async fn rejected(&self, _: Uuid, challenge: &str) -> Result<Option<Bearer>, McpError> {
        assert!(challenge.starts_with("Bearer"), "{challenge}");
        self.asked.lock().unwrap().push("rejected");
        match self.after {
            Some(token) => Ok(Some(Bearer::new(token, 2))),
            None => Err(McpError::Unauthorized),
        }
    }
    async fn insufficient_scope(&self, _: Uuid, _: &str) {
        self.asked.lock().unwrap().push("scope");
    }
}

/// `locked` called on a server whose bearer is `after` once `stale` was
/// refused, and how often the owner was told of the refusal.
async fn locked(after: Option<&'static str>) -> (Result<Value, McpError>, usize) {
    let owner = Arc::new(Owner {
        after,
        asked: Mutex::default(),
    });
    let world = http_with(owner.clone(), Arc::new(RuntimeClock::new()));
    world.configure();
    let (session, _grant) = world.open().await;
    let arguments = Some(json!({ "in": true }));
    let answer = session.call_tool("locked", arguments, PATIENT).await;
    let asked = owner.asked.lock().unwrap();
    let refusals = asked.iter().filter(|each| **each == "rejected").count();
    (answer, refusals)
}

#[tokio::test]
async fn spec_mcpport_005_unauthorized_then_authorized() {
    let (answer, refusals) = locked(Some("fresh")).await;
    assert_eq!(answer.unwrap()["structuredContent"]["in"], true);
    assert_eq!(refusals, 1);
}

#[tokio::test]
async fn spec_mcpport_005_still_unauthorized() {
    for after in [None, Some("wrong")] {
        let (answer, refusals) = locked(after).await;
        assert_eq!(answer, Err(McpError::Unauthorized), "{after:?}");
        assert_eq!(refusals, 1, "{after:?}");
    }
}

#[tokio::test]
async fn spec_mcpport_006_cancelled_call() {
    for world in worlds() {
        let (session, _owner) = world.open().await;
        for batch in 0..=crate::connection::MAX_IN_FLIGHT / 8 {
            let mut calls: Vec<_> = (0..8)
                .map(|_| session.call_tool("slow", None, PATIENT))
                .collect();
            let gave_up = async {
                world
                    .told(session.as_ref(), 8 * (batch + 1), 8 * batch)
                    .await;
            };
            let answers = std::future::poll_fn(|context| {
                for call in &mut calls {
                    if let Poll::Ready(answer) = call.as_mut().poll(context) {
                        return Poll::Ready(answer);
                    }
                }
                Poll::Pending
            });
            tokio::select! {
                answer = answers => panic!("{:?}: {answer:?}", world.kind),
                () = gave_up => {}
            }
            drop(calls);
            let had = 8 * (batch + 1);
            world.told(session.as_ref(), had, had).await;
        }
        echoes(session.as_ref(), world.kind).await;
    }
}

#[tokio::test]
async fn spec_mcpport_008_revoked_with_sessions() {
    for world in worlds() {
        let (first, owner) = world.open().await;
        let second = world.try_open(owner.clone()).await.unwrap();
        let (other, _other_owner) = world.open().await;
        let waiting = first.call_tool("slow", None, PATIENT);
        let (waited, ()) = tokio::join!(biased; waiting, async { owner.revoke() });
        assert_eq!(waited, Err(McpError::Closed), "{:?}", world.kind);
        let after = second.call_tool("echo", None, PATIENT).await;
        assert_eq!(after, Err(McpError::Closed), "{:?}", world.kind);
        echoes(other.as_ref(), world.kind).await;
    }
}

#[tokio::test]
async fn a_grant_revoked_before_its_session_opens_opens_nothing() {
    for world in worlds() {
        let owner = McpOwner::new(conversation());
        owner.revoke();
        let refused = world.try_open(owner).await.err();
        assert_eq!(refused, Some(McpError::Closed), "{:?}", world.kind);
    }
}

#[tokio::test]
async fn an_opening_meets_the_set_as_it_is_then() {
    for world in worlds() {
        let owner = || McpOwner::new(conversation());
        match &world.target {
            Target::Stdio(launch) => {
                let mut edited = launch.clone();
                edited.environment.insert("EDITED".into(), "1".into());
                world.set.replace_all(vec![edited], Vec::new()).unwrap();
            }
            Target::Remote(remote) => {
                let id = Uuid::from_u128(8);
                let edited = RemoteMcpServer::new(id, SERVER, remote.url().as_str()).unwrap();
                world.set.replace_all(Vec::new(), vec![edited]).unwrap();
            }
        }
        let refused = world.try_open(owner()).await.err();
        assert_eq!(
            refused,
            Some(McpError::ConfigurationChanged),
            "{:?}",
            world.kind
        );
        world.set.replace_all(Vec::new(), Vec::new()).unwrap();
        let refused = world.try_open(owner()).await.err();
        assert_eq!(refused, Some(McpError::NotConfigured), "{:?}", world.kind);
    }
}
