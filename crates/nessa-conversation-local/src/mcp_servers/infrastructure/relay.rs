use super::built_in::{serve, Served};
use super::grants::ConversationGrants;
use super::TeamRelay;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::mcp_servers::{
    reaches_server, CallGate, McpConfigured, McpError, McpOpener, McpOwner, McpServerLaunch,
    OpenMcpSession, RemoteMcpServer, INITIALIZE_TIMEOUT,
};
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_mcp_servers::application::{BuiltInServer, TeamSession, TeamStandIn};
use nessa_mcp_servers::domain::{
    admit, configuration_digest, remote_configuration_digest, team_configuration_digest,
    ConfigurationKey, StandInRefusal, MANAGED_SERVER_NAME,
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
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
pub const ANSWER_TIMEOUT: Duration = INITIALIZE_TIMEOUT.saturating_add(HELLO_TIMEOUT);
const NO_CONVERSATION: &str =
    "this MCP stand-in belongs to no open conversation; start a new session";
const UNKNOWN: &str = "no MCP server is configured under that name";
const NOT_TEAM: &str = "this chat belongs to a team: it reaches its profile's connectors only";
const NOW_TEAM: &str = "this chat belongs to a team now; start a new session";
const DETACHED: &str = "connector_use_denied";
const REACH_UNKNOWN: &str = "this chat's reach could not be read; try again";
const TEAM_UNREADY: &str = "team connectors are not ready yet; start a new session";
const CHANGED: &str = "the MCP server is configured differently now; start a new session";

pub fn launch_digest(key: &ConfigurationKey, launch: &McpServerLaunch) -> String {
    configuration_digest(
        key,
        &launch.server.command,
        &launch.server.args,
        &launch.environment,
    )
}

pub fn built_in_digest(key: &ConfigurationKey, server: &dyn BuiltInServer) -> String {
    let mut inputs = server.configuration();
    if let Some(skills) = server.skills() {
        inputs.extend(skills.digest_inputs());
    }
    configuration_digest(key, Path::new(server.name()), &inputs, &BTreeMap::new())
}

pub fn team_digest(key: &ConfigurationKey, stand_in: &TeamStandIn) -> String {
    team_configuration_digest(key, stand_in.connector.as_str(), stand_in.url.as_str())
}

pub type TeamSlot = Arc<OnceLock<Arc<dyn TeamRelay>>>;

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

fn wire_refusal(refusal: StandInRefusal) -> Refusal {
    match refusal {
        StandInRefusal::UnknownSession => Refusal::UnknownSession,
        StandInRefusal::UnknownServer => Refusal::UnknownServer,
        StandInRefusal::ConfigurationChanged => Refusal::ConfigurationChanged,
        StandInRefusal::Unavailable => Refusal::Unavailable,
    }
}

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

pub async fn write_line(
    output: &mut (impl AsyncWrite + Unpin),
    value: &impl Serialize,
) -> io::Result<()> {
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    output.write_all(&line).await?;
    output.flush().await
}

pub fn opening_refused(error: McpError) -> (StandInRefusal, String) {
    match error {
        McpError::Closed => (StandInRefusal::UnknownSession, NO_CONVERSATION.into()),
        McpError::ConfigurationChanged => (StandInRefusal::ConfigurationChanged, CHANGED.into()),
        McpError::NotConfigured => (StandInRefusal::UnknownServer, UNKNOWN.into()),
        error => (StandInRefusal::Unavailable, said(&error.to_string())),
    }
}

pub enum AdmittedServer {
    Stdio(McpServerLaunch),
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

pub struct Relay {
    servers: Arc<dyn McpConfigured>,
    opener: Arc<dyn McpOpener>,
    grants: ConversationGrants,
    key: ConfigurationKey,
    built_in: Vec<Arc<dyn BuiltInServer>>,
    lent_tools: Option<Arc<dyn BuiltInServer>>,
    team: Option<TeamSlot>,
    runs: Runs,
}
impl Relay {
    pub fn new(
        servers: Arc<impl McpConfigured + McpOpener + 'static>,
        grants: ConversationGrants,
        key: ConfigurationKey,
    ) -> Self {
        Self {
            opener: servers.clone(),
            servers,
            grants,
            key,
            built_in: Vec::new(),
            lent_tools: None,
            team: None,
            runs: Runs::default(),
        }
    }

    pub fn with_runs(mut self, runs: Runs) -> Self {
        self.runs = runs;
        self
    }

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

    pub fn with_built_in(mut self, server: Arc<dyn BuiltInServer>) -> Self {
        self.built_in.push(server);
        self
    }

    pub fn with_lent_tools(mut self, server: Arc<dyn BuiltInServer>) -> Self {
        self.lent_tools = Some(server);
        self
    }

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

    pub async fn open_admitted(
        &self,
        admitted: &AdmittedServer,
        owner: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, (StandInRefusal, String)> {
        match admitted {
            AdmittedServer::Stdio(launch) => self.opener.open_as(launch, owner).await,
            AdmittedServer::Remote(remote) => self.opener.open_remote_as(remote, owner).await,
        }
        .map_err(opening_refused)
    }

    pub async fn serve(&self, connection: impl AsyncRead + AsyncWrite + Unpin + Send) {
        self.serve_from(connection, None).await;
    }

    pub async fn serve_from(
        &self,
        connection: impl AsyncRead + AsyncWrite + Unpin + Send,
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
        let server = hello.server.clone();
        let refused = |reason: StandInRefusal, message: String| {
            tracing::warn!(%server, ?reason, %message, "refused an MCP stand-in");
            Answer::Refused {
                reason: wire_refusal(reason),
                message,
            }
        };
        if let Some(borrower) = self.grants.borrower(&hello.session) {
            let lent = self
                .lent_tools
                .as_ref()
                .filter(|server| origin.is_none() && server.name() == hello.server);
            let Some(server) = lent.cloned() else {
                let answer = refused(StandInRefusal::UnknownServer, UNKNOWN.into());
                let _ = write_line(&mut output, &answer).await;
                return;
            };
            if write_line(&mut output, &Answer::Accepted).await.is_err() {
                return;
            }
            let served = Served {
                server,
                owner: borrower,
                gate: None,
                runs: self.runs.clone(),
            };
            serve(served, input, output).await;
            return;
        }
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
                    owner,
                    gate,
                    runs: self.runs.clone(),
                },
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
                    session.serve(Box::new(input), Box::new(output)).await;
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
        let owner = if origin.is_none() && hello.server == MANAGED_SERVER_NAME {
            owner.handing(self.grants.shell_environment(&hello.session))
        } else {
            owner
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
        session.serve(Box::new(input), Box::new(output)).await;
    }

    async fn serve_team(
        &self,
        hello: &Hello,
        owner: McpOwner,
        team: Arc<dyn TeamRelay>,
        stand_ins: &[TeamStandIn],
    ) -> Result<Box<dyn OpenMcpSession>, (StandInRefusal, String)> {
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
}

pub fn said(message: &str) -> String {
    message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(512)
        .collect()
}

#[cfg(all(test, unix))]
#[path = "../../../tests/mcp_servers/team_relay.rs"]
mod team_tests;
