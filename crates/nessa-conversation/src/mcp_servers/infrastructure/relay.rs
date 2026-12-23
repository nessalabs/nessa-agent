//! The relay socket: where stand-ins reach the gateway's one connection to
//! each server.
//!
//! ```text
//! nessa mcp-relay ──hello {server, configuration}──▶ Relay::serve
//!                 ◀─{accepted} or {refused, message}─┘   │ admit against McpServers::configured, then open_as what was admitted
//!                 ◀═══ MCP frames, both ways ═══════════▶ StandIn::serve
//! ```
//!
//! One line each way, then the stand-in's bytes. A hello naming the server
//! the gateway serves itself ([`BuiltInServer`]) is admitted against that
//! server's digest ([`built_in_digest`]) and served here
//! (`built_in::serve`), never relayed to a process. A hello that is not one
//! JSON line of at most [`MAX_HELLO_BYTES`] within [`HELLO_TIMEOUT`] is closed
//! without an answer.
use super::built_in::{serve, Served};
use super::grants::ConversationGrants;
use super::TeamRelay;
use crate::mcp_servers::application::{BuiltInServer, TeamSession, TeamStandIn};
use crate::mcp_servers::domain::{
    admit, configuration_digest, remote_configuration_digest, team_configuration_digest,
    ConfigurationKey, StandInRefusal,
};
#[cfg(unix)]
use crate::timer::clock;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::mcp::{
    reaches_server, CallGate, McpError, McpOwner, McpServerLaunch, McpServers, McpSession,
    RemoteMcpServer, INITIALIZE_TIMEOUT,
};
use nessa_telemetry::Runs;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io,
    path::Path,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};

pub use nessa_protocol::mcp_stand_in::{Answer, Hello, Refusal, MAX_HELLO_BYTES};
/// How long a stand-in has to say hello once connected.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a stand-in waits for its answer: the server may be starting.
pub const ANSWER_TIMEOUT: Duration = INITIALIZE_TIMEOUT.saturating_add(HELLO_TIMEOUT);
/// What a stand-in whose token no live grant holds is told.
const NO_CONVERSATION: &str =
    "this MCP stand-in belongs to no open conversation; start a new session";
/// What a stand-in of a server since removed is told.
const UNKNOWN: &str = "no MCP server is configured under that name";
/// What a team chat's stand-in for anything but its profile's connectors is told.
const NOT_TEAM: &str = "this chat belongs to a team: it reaches its profile's connectors only";
/// What a person's session is told once its chat belongs to a team.
const NOW_TEAM: &str = "this chat belongs to a team now; start a new session";
/// What a team connector's session is told once the chat's profile no longer has it.
const DETACHED: &str = "connector_use_denied";
/// What a team chat's stand-in is told before the team's connectors are wired.
const REACH_UNKNOWN: &str = "this chat's reach could not be read; try again";
const TEAM_UNREADY: &str = "team connectors are not ready yet; start a new session";
/// What a stand-in of a server since edited is told.
const CHANGED: &str = "the MCP server is configured differently now; start a new session";

/// The digest a stand-in for `launch` carries, keyed with this process's
/// `key`: its command, arguments and whole environment
/// ([`configuration_digest`]). The one place a launch's fields are chosen
/// for it, read by the stand-ins handed to each open and by the relay that
/// admits them. The working directory is the gateway's, one for every server
/// in a run, and not in it.
pub fn launch_digest(key: &ConfigurationKey, launch: &McpServerLaunch) -> String {
    configuration_digest(
        key,
        &launch.server.command,
        &launch.server.args,
        &launch.environment,
    )
}

/// The digest a stand-in for the built-in `server` carries, keyed with this
/// process's `key`: its name and everything it says changes what it does
/// ([`BuiltInServer::configuration`]), so a stand-in handed out under
/// another is refused `configuration-changed`.
pub fn built_in_digest(key: &ConfigurationKey, server: &dyn BuiltInServer) -> String {
    let mut inputs = server.configuration();
    if let Some(skills) = server.skills() {
        inputs.extend(skills.digest_inputs());
    }
    configuration_digest(key, Path::new(server.name()), &inputs, &BTreeMap::new())
}

/// The digest a team chat's stand-in for `stand_in` carries, keyed with
/// this process's `key`: the connector and its URL.
pub fn team_digest(key: &ConfigurationKey, stand_in: &TeamStandIn) -> String {
    team_configuration_digest(key, stand_in.connector.as_str(), stand_in.url.as_str())
}

/// Where the team relay is put once composition has it; the stand-ins and
/// the relay read the same one.
pub type TeamSlot = Arc<OnceLock<Arc<dyn TeamRelay>>>;

/// What a chat's session may reach, asked again before each of its requests:
/// a person's session only while the chat is still a person's, a team
/// connector's only while the chat's profile still has it, and a request that
/// reaches what the server holds only when `connector.use` allows it now.
struct ChatGate {
    team: Arc<dyn TeamRelay>,
    session: SessionId,
    connector: Option<ConnectorId>,
}

#[async_trait::async_trait]
impl CallGate for ChatGate {
    async fn admit(&self, method: &str) -> Result<(), String> {
        let Some(connector) = &self.connector else {
            return match self.team.session(&self.session).await {
                TeamSession::Personal => Ok(()),
                TeamSession::Team(_) => Err(NOW_TEAM.to_owned()),
                TeamSession::Unknown => Err(REACH_UNKNOWN.to_owned()),
            };
        };
        if reaches_server(method) {
            return self
                .team
                .admit(&self.session, connector, method)
                .await
                .map(|_| ());
        }
        match self.team.session(&self.session).await {
            TeamSession::Team(stand_ins)
                if stand_ins
                    .iter()
                    .any(|stand_in| &stand_in.connector == connector) =>
            {
                Ok(())
            }
            TeamSession::Unknown => Err(REACH_UNKNOWN.to_owned()),
            _ => Err(DETACHED.to_owned()),
        }
    }
}

impl From<StandInRefusal> for Refusal {
    fn from(refusal: StandInRefusal) -> Self {
        match refusal {
            StandInRefusal::UnknownSession => Self::UnknownSession,
            StandInRefusal::UnknownServer => Self::UnknownServer,
            StandInRefusal::ConfigurationChanged => Self::ConfigurationChanged,
            StandInRefusal::Unavailable => Self::Unavailable,
        }
    }
}

/// One JSON line of at most [`MAX_HELLO_BYTES`], newline included, or `None`.
pub async fn read_line<T: for<'de> Deserialize<'de>>(
    input: &mut (impl AsyncBufRead + Unpin),
) -> Option<T> {
    let mut line = Vec::new();
    input
        .take(MAX_HELLO_BYTES as u64)
        .read_until(b'\n', &mut line)
        .await
        .ok()?;
    if line.last() != Some(&b'\n') {
        return None;
    }
    serde_json::from_slice(&line).ok()
}

/// `value` as one line.
pub async fn write_line(
    output: &mut (impl AsyncWrite + Unpin),
    value: &impl Serialize,
) -> io::Result<()> {
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    output.write_all(&line).await?;
    output.flush().await
}

/// Why, and with what message, a stand-in whose session could not open is
/// refused. An opening refused [`McpError::Closed`] had its grant revoked
/// while it opened — the only reason `open` gives it — so it is as stale as a
/// token refused at the door; one refused
/// [`McpError::ConfigurationChanged`] or [`McpError::NotConfigured`] met a
/// set replaced since its admission, and is refused as the admission would
/// refuse it now; anything else, its server could not be made ready.
pub fn opening_refused(error: McpError) -> (StandInRefusal, String) {
    match error {
        McpError::Closed => (StandInRefusal::UnknownSession, NO_CONVERSATION.into()),
        // Replaced between the admission and the opening: refused as it
        // would have been had the replacement landed first.
        McpError::ConfigurationChanged => (StandInRefusal::ConfigurationChanged, CHANGED.into()),
        McpError::NotConfigured => (StandInRefusal::UnknownServer, UNKNOWN.into()),
        error => (StandInRefusal::Unavailable, said(&error.to_string())),
    }
}

/// What a hello was admitted against: the stdio launch or the remote server
/// as configured at admission. Opening uses that value, so a replacement
/// since is [`McpError::ConfigurationChanged`].
pub enum AdmittedServer {
    /// A local process.
    Stdio(McpServerLaunch),
    /// A remote endpoint.
    Remote(RemoteMcpServer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandInOrigin {
    pub conversation: String,
    pub server: String,
}
impl StandInOrigin {
    fn holds(&self, session: &SessionId) -> bool {
        session.as_str() == self.conversation
    }
}

/// The gateway's side of the relay socket.
pub struct Relay {
    /// The live set, whose digests each hello is admitted against as they
    /// are then, and where its session is opened.
    servers: McpServers,
    /// The tokens issued to open conversations' harnesses.
    grants: ConversationGrants,
    /// This process's key for each configuration's digest.
    key: ConfigurationKey,
    /// The servers the gateway serves itself, each admitted by its own digest.
    built_in: Vec<Arc<dyn BuiltInServer>>,
    /// Whose chats are a team's, and their connectors; `None` serves every
    /// chat as a person's.
    team: Option<TeamSlot>,
    /// Begins the run of each tool call the gateway answers itself.
    runs: Runs,
}
impl Relay {
    pub fn new(servers: McpServers, grants: ConversationGrants, key: ConfigurationKey) -> Self {
        Self {
            servers,
            grants,
            key,
            built_in: Vec::new(),
            team: None,
            runs: Runs::default(),
        }
    }

    /// This relay, telling what its tool calls go through to whoever `runs`
    /// tell.
    pub fn with_runs(mut self, runs: Runs) -> Self {
        self.runs = runs;
        self
    }

    /// This relay, asking `team` which chats are a team's before admitting
    /// their stand-ins: until it is filled, every stand-in is refused.
    pub fn with_team(mut self, team: TeamSlot) -> Self {
        self.team = Some(team);
        self
    }

    async fn team_session(
        &self,
        session: &SessionId,
    ) -> Result<Option<(Arc<dyn TeamRelay>, Vec<TeamStandIn>)>, String> {
        let Some(slot) = &self.team else {
            return Ok(None);
        };
        let team = slot.get().cloned().ok_or_else(|| TEAM_UNREADY.to_owned())?;
        match team.session(session).await {
            TeamSession::Personal => Ok(None),
            TeamSession::Team(stand_ins) => Ok(Some((team, stand_ins))),
            TeamSession::Unknown => Err(REACH_UNKNOWN.to_owned()),
        }
    }

    /// This relay, serving `server` itself under its name, in place of any
    /// configured server of the same name.
    pub fn with_built_in(mut self, server: Arc<dyn BuiltInServer>) -> Self {
        self.built_in.push(server);
        self
    }

    /// The server `hello` names as it is configured now, when the hello's
    /// digest is that configuration's ([`launch_digest`]): against the set
    /// as it is now, a stand-in of a server since edited — its environment
    /// alone included — is refused `configuration-changed`, of one since
    /// removed `unknown-server`.
    pub fn admitted(&self, hello: &Hello) -> Result<AdmittedServer, StandInRefusal> {
        let configured = self.servers.configured();
        let remotes = self.servers.configured_remotes();
        let mut digests = configured
            .iter()
            .map(|launch| (launch.server.name.clone(), launch_digest(&self.key, launch)))
            .collect::<BTreeMap<_, _>>();
        for remote in &remotes {
            digests.insert(
                remote.name().to_owned(),
                remote_configuration_digest(
                    &self.key,
                    &remote.id().to_string(),
                    remote.url().as_str(),
                ),
            );
        }
        admit(&hello.server, &hello.configuration, &digests)?;
        if let Some(launch) = configured
            .into_iter()
            .find(|launch| launch.server.name == hello.server)
        {
            return Ok(AdmittedServer::Stdio(launch));
        }
        remotes
            .into_iter()
            .find(|remote| remote.name() == hello.server)
            .map(AdmittedServer::Remote)
            .ok_or(StandInRefusal::UnknownServer)
    }

    /// One session, and one server process, on `admitted` for `owner`'s
    /// stand-in alone: its harness session's, ended with it or with its
    /// grant. Opened only on the configuration the stand-in was admitted
    /// against: a set replaced since is refused as the admission would refuse
    /// it now ([`McpServers::open_as`]).
    pub async fn open_admitted(
        &self,
        admitted: &AdmittedServer,
        owner: McpOwner,
    ) -> Result<McpSession, (StandInRefusal, String)> {
        match admitted {
            AdmittedServer::Stdio(launch) => self.servers.open_as(launch, owner).await,
            AdmittedServer::Remote(remote) => self.servers.open_remote_as(remote, owner).await,
        }
        .map_err(opening_refused)
    }

    /// Serve one stand-in's connection until it, or its server, ends. Its end —
    /// a clean close, a broken socket, a relay killed outright — closes its
    /// session and stops its server's process group.
    pub async fn serve(&self, connection: impl AsyncRead + AsyncWrite + Unpin) {
        self.serve_from(connection, None).await;
    }

    pub async fn serve_from(
        &self,
        connection: impl AsyncRead + AsyncWrite + Unpin,
        origin: Option<&StandInOrigin>,
    ) {
        let (input, mut output) = tokio::io::split(connection);
        let mut input = BufReader::new(input);
        let Ok(Some(hello)) =
            nessa_timer::clock::timeout(HELLO_TIMEOUT, read_line::<Hello>(&mut input)).await
        else {
            tracing::warn!("an MCP stand-in sent no readable hello in time; closed");
            return;
        };
        // Every refusal is said here as well as to the stand-in: the harness
        // only reports its server's connection as closed.
        let server = hello.server.clone();
        let refused = |reason: StandInRefusal, message: String| {
            tracing::warn!(%server, ?reason, %message, "refused an MCP stand-in");
            Answer::Refused {
                reason: reason.into(),
                message,
            }
        };
        // Whose it is, before anything about the server is said.
        let Some(owner) = self
            .grants
            .owner(&hello.session)
            .filter(|owner| origin.is_none_or(|origin| origin.holds(owner.session())))
        else {
            let message = NO_CONVERSATION;
            let answer = refused(StandInRefusal::UnknownSession, message.into());
            let _ = write_line(&mut output, &answer).await;
            return;
        };
        if origin.is_some_and(|origin| origin.server != hello.server) {
            let answer = refused(StandInRefusal::UnknownServer, UNKNOWN.into());
            let _ = write_line(&mut output, &answer).await;
            return;
        }
        let team = match self.team_session(owner.session()).await {
            Ok(team) => team,
            Err(message) => {
                let answer = refused(StandInRefusal::Unavailable, message);
                let _ = write_line(&mut output, &answer).await;
                return;
            }
        };
        if let Some(server) = self.built_in.iter().find(|server| {
            server.name() == hello.server && !(team.is_some() && server.person_credentials())
        }) {
            let digests = BTreeMap::from([(
                server.name().to_owned(),
                built_in_digest(&self.key, server.as_ref()),
            )]);
            if let Err(reason) = admit(&hello.server, &hello.configuration, &digests) {
                let answer = refused(reason, CHANGED.into());
                let _ = write_line(&mut output, &answer).await;
                return;
            }
            if write_line(&mut output, &Answer::Accepted).await.is_err() {
                return;
            }
            let session = owner.session().clone();
            let gate = self
                .team
                .as_ref()
                .and_then(|slot| slot.get().cloned())
                .filter(|_| server.person_credentials())
                .map(|team| -> Arc<dyn CallGate> {
                    Arc::new(ChatGate {
                        team,
                        session: session.clone(),
                        connector: None,
                    })
                });
            serve(
                Served {
                    server: server.clone(),
                    session,
                    gate,
                    runs: self.runs.clone(),
                },
                hello.session,
                self.grants.clone(),
                input,
                output,
            )
            .await;
            return;
        }
        if let Some((team, stand_ins)) = team {
            let answer = self.serve_team(&hello, owner, team, &stand_ins).await;
            match answer {
                Ok(session) => {
                    let _ = nessa_timer::clock::timeout(HELLO_TIMEOUT, session.wait_initial_list())
                        .await;
                    if write_line(&mut output, &Answer::Accepted).await.is_err() {
                        session.close().await;
                        return;
                    }
                    session.serve(input, output).await;
                }
                Err((reason, message)) => {
                    let _ = write_line(&mut output, &refused(reason, message)).await;
                }
            }
            return;
        }
        let admitted = match self.admitted(&hello) {
            Ok(admitted) => admitted,
            Err(reason) => {
                let message = match reason {
                    StandInRefusal::UnknownServer => UNKNOWN,
                    _ => CHANGED,
                };
                let _ = write_line(&mut output, &refused(reason, message.into())).await;
                return;
            }
        };
        let owner = match self.team.as_ref().and_then(|slot| slot.get().cloned()) {
            Some(team) => {
                let session = owner.session().clone();
                owner.gated(Arc::new(ChatGate {
                    team,
                    session,
                    connector: None,
                }))
            }
            None => owner,
        };
        let session = match self.open_admitted(&admitted, owner).await {
            Ok(session) => session,
            Err((reason, message)) => {
                let _ = write_line(&mut output, &refused(reason, message)).await;
                return;
            }
        };
        let _ = nessa_timer::clock::timeout(HELLO_TIMEOUT, session.wait_initial_list()).await;
        if write_line(&mut output, &Answer::Accepted).await.is_err() {
            session.close().await;
            return;
        }
        // The reader keeps whatever it buffered past the hello.
        session.serve(input, output).await;
    }

    /// A team chat's stand-in: one of its profile's connectors as they are
    /// now, opened under the team's credential, each request checked against
    /// the turn running then ([`CallGate`]).
    async fn serve_team(
        &self,
        hello: &Hello,
        owner: McpOwner,
        team: Arc<dyn TeamRelay>,
        stand_ins: &[TeamStandIn],
    ) -> Result<McpSession, (StandInRefusal, String)> {
        let Some(stand_in) = stand_ins
            .iter()
            .find(|stand_in| stand_in.name == hello.server)
        else {
            return Err((StandInRefusal::UnknownServer, NOT_TEAM.into()));
        };
        let digests = BTreeMap::from([(stand_in.name.clone(), team_digest(&self.key, stand_in))]);
        admit(&hello.server, &hello.configuration, &digests)
            .map_err(|reason| (reason, CHANGED.to_owned()))?;
        let session = owner.session().clone();
        let gate = Arc::new(ChatGate {
            team: team.clone(),
            session: session.clone(),
            connector: Some(stand_in.connector.clone()),
        });
        team.open(&session, stand_in, owner.gated(gate))
            .await
            .map_err(opening_refused)
    }

    /// Accept stand-ins on `relay` until the task is dropped.
    #[cfg(unix)]
    pub async fn listen(self: std::sync::Arc<Self>, relay: BoundRelay) {
        loop {
            match relay.listener.accept().await {
                Ok((connection, _)) => {
                    let relay = self.clone();
                    tokio::spawn(async move { relay.serve(connection).await });
                }
                Err(error) => {
                    tracing::warn!(%error, "MCP relay socket could not accept a stand-in");
                    clock::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
}

/// `message` as a refusal says it: control characters as spaces, at most
/// 512 characters, so the answer stays one line within [`MAX_HELLO_BYTES`]
/// however JSON escapes it.
pub fn said(message: &str) -> String {
    message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(512)
        .collect()
}

/// The relay socket, bound, and the lock that says this gateway holds it.
/// Both are held for as long as this lives; the lock is released when it is
/// dropped or the process ends, however it ends.
#[cfg(unix)]
#[derive(Debug)]
pub struct BoundRelay {
    listener: tokio::net::UnixListener,
    _lock: std::fs::File,
}

/// Bind the relay socket at `socket`, in a private directory of its own.
///
/// An exclusive lock on `<socket>.lock` beside it, held as long as the
/// [`BoundRelay`], decides which gateway holds the socket: while another
/// holds it, the bind fails with `AddrInUse` and nothing is touched; once
/// none does, a socket an earlier run left behind is replaced. Anything at
/// the path that is not a socket fails the bind.
/// `<socket>.lock`: the lock beside the relay socket, named after all of it.
#[cfg(unix)]
pub fn lock_path(socket: &std::path::Path) -> std::path::PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}

#[cfg(unix)]
pub async fn bind(socket: &std::path::Path) -> io::Result<BoundRelay> {
    use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
    use std::os::unix::io::AsRawFd;
    let directory = socket
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "socket has no directory"))?;
    nessa_local_storage::create_directory(directory)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(lock_path(socket))?;
    // SAFETY: flock has no memory preconditions; the descriptor is open.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "another gateway holds this relay socket",
        ));
    }
    match std::fs::symlink_metadata(socket) {
        Ok(found) if found.file_type().is_socket() => std::fs::remove_file(socket)?,
        Ok(_) => return Err(io::Error::new(io::ErrorKind::AlreadyExists, "not a socket")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(BoundRelay {
        listener: tokio::net::UnixListener::bind(socket)?,
        _lock: lock,
    })
}

#[cfg(all(test, unix))]
#[path = "../../../tests/mcp_servers/team_relay.rs"]
mod team_tests;
