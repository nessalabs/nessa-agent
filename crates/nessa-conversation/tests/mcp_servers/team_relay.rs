//! A team chat's stand-ins reach its profile's connectors and nothing else:
//! not its members' configured servers, not a built-in server that acts with
//! a person's own sign-in, and nothing at all before the team relay is wired.
use super::{
    built_in_digest, read_line, team_digest, write_line, Answer, ConversationGrants, Hello,
    Refusal, Relay, TeamSlot,
};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer, TeamSession, TeamStandIn};
use crate::mcp_servers::domain::ConfigurationKey;
use crate::mcp_servers::infrastructure::OsTokens;
use crate::mcp_servers::infrastructure::TeamRelay;
use nessa_auth::domain::OrganizationId;
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_mcp_client::McpServers;
use nessa_sdk::application::agent_execution::mcp_servers::{
    McpError, McpOwner, McpServerLaunch, OpenMcpSession,
};
use nessa_sdk::domain::agent_execution::sessions::SessionId;
use nessa_sdk::infrastructure::acp::sessions::{StandInGrants, StdioMcpServer};
use nessa_sdk::infrastructure::clock::RuntimeClock;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

fn key() -> ConfigurationKey {
    ConfigurationKey::new([5; 32])
}

struct Tools {
    name: &'static str,
    person: bool,
}

impl BuiltInServer for Tools {
    fn name(&self) -> &str {
        self.name
    }
    fn configuration(&self) -> Vec<String> {
        Vec::new()
    }
    fn tools(&self) -> Vec<Value> {
        Vec::new()
    }
    fn person_credentials(&self) -> bool {
        self.person
    }
    fn call(
        &self,
        _: &SessionId,
        _: String,
        _: String,
        _: Value,
        _: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        Box::pin(async { unreachable!("no call is made") })
    }
}

fn linear() -> TeamStandIn {
    TeamStandIn {
        organization: OrganizationId::new("org").unwrap(),
        connector: ConnectorId::new("cn_abcdefghij").unwrap(),
        name: "linear".into(),
        url: "https://mcp.linear.example/mcp".parse().unwrap(),
    }
}

struct Team {
    session: Mutex<TeamSession>,
    opened: Mutex<Vec<(String, TeamStandIn)>>,
    admitted: Mutex<Vec<ConnectorId>>,
}

#[async_trait::async_trait]
impl TeamRelay for Team {
    async fn session(&self, _: &SessionId) -> TeamSession {
        self.session.lock().unwrap().clone()
    }
    async fn admit(
        &self,
        _: &SessionId,
        connector: &ConnectorId,
        _: &str,
    ) -> Result<TeamStandIn, String> {
        self.admitted.lock().unwrap().push(connector.clone());
        Err("connector_use_denied".into())
    }
    async fn open(
        &self,
        session: &SessionId,
        stand_in: &TeamStandIn,
        _: McpOwner,
    ) -> Result<Box<dyn OpenMcpSession>, McpError> {
        self.opened
            .lock()
            .unwrap()
            .push((session.as_str().to_owned(), stand_in.clone()));
        Err(McpError::Unreachable)
    }
}

struct Opened {
    relay: Arc<Relay>,
    token: String,
    team: Option<Arc<Team>>,
    _grant: nessa_sdk::infrastructure::acp::sessions::StandInGrant,
}

const PERSON: &str = "person-tools";
const SHARED: &str = "shared-tools";

fn opened(session: Option<TeamSession>) -> Opened {
    let launch = McpServerLaunch {
        server: StdioMcpServer {
            name: "linear-personal".into(),
            command: "/bin/true".into(),
            args: Vec::new(),
        },
        working_directory: std::env::temp_dir(),
        environment: std::collections::BTreeMap::new(),
    };
    let servers = McpServers::new(vec![launch], Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new("conversation").unwrap());
    let token = grant.environment()[0].1.clone();
    let slot = TeamSlot::default();
    let team = session.map(|session| {
        Arc::new(Team {
            session: Mutex::new(session),
            opened: Mutex::new(Vec::new()),
            admitted: Mutex::new(Vec::new()),
        })
    });
    if let Some(team) = &team {
        let relay: Arc<dyn TeamRelay> = team.clone();
        assert!(slot.set(relay).is_ok());
    }
    let relay = Relay::new(Arc::new(servers), grants, key())
        .with_team(slot)
        .with_built_in(Arc::new(Tools {
            name: PERSON,
            person: true,
        }))
        .with_built_in(Arc::new(Tools {
            name: SHARED,
            person: false,
        }));
    Opened {
        relay: Arc::new(relay),
        token,
        team,
        _grant: grant,
    }
}

impl Opened {
    async fn hello(&self, server: &str, configuration: &str) -> Answer {
        let (client, end) = tokio::io::duplex(1 << 16);
        let relay = self.relay.clone();
        tokio::spawn(async move { relay.serve(end).await });
        let (from, mut to) = tokio::io::split(client);
        let mut from = tokio::io::BufReader::new(from);
        let hello = Hello {
            server: server.into(),
            configuration: configuration.into(),
            session: self.token.clone(),
        };
        write_line(&mut to, &hello).await.unwrap();
        read_line::<Answer>(&mut from).await.unwrap()
    }

    fn opened(&self) -> Vec<(String, TeamStandIn)> {
        self.team.as_ref().unwrap().opened.lock().unwrap().clone()
    }
}

fn refusal(answer: &Answer) -> Option<Refusal> {
    match answer {
        Answer::Refused { reason, .. } => Some(*reason),
        Answer::Accepted => None,
    }
}

fn tools(name: &'static str, person: bool) -> Tools {
    Tools { name, person }
}

#[tokio::test]
async fn spec_conn_008_unwired_refused() {
    let opened = opened(None);
    let digest = built_in_digest(&key(), &tools(SHARED, false));
    let answer = opened.hello(SHARED, &digest).await;
    assert_eq!(refusal(&answer), Some(Refusal::Unavailable));
}

#[tokio::test]
async fn spec_conn_008_member_servers_refused() {
    let opened = opened(Some(TeamSession::Team(vec![linear()])));
    let answer = opened.hello("linear-personal", "anything").await;
    assert_eq!(refusal(&answer), Some(Refusal::UnknownServer));
    let digest = built_in_digest(&key(), &tools(PERSON, true));
    let answer = opened.hello(PERSON, &digest).await;
    assert_eq!(refusal(&answer), Some(Refusal::UnknownServer));
    let digest = built_in_digest(&key(), &tools(SHARED, false));
    assert_eq!(opened.hello(SHARED, &digest).await, Answer::Accepted);
    assert!(opened.opened().is_empty());
}

#[tokio::test]
async fn spec_conn_008_team_credential_only() {
    let opened = opened(Some(TeamSession::Team(vec![linear()])));
    let mut moved = linear();
    moved.url = "https://elsewhere.example/mcp".parse().unwrap();
    let answer = opened.hello("linear", &team_digest(&key(), &moved)).await;
    assert_eq!(refusal(&answer), Some(Refusal::ConfigurationChanged));
    assert!(opened.opened().is_empty());

    let answer = opened
        .hello("linear", &team_digest(&key(), &linear()))
        .await;
    assert_eq!(refusal(&answer), Some(Refusal::Unavailable));
    assert_eq!(opened.opened(), vec![("conversation".to_owned(), linear())]);
}

#[tokio::test]
async fn spec_conn_008_personal_chat() {
    let opened = opened(Some(TeamSession::Personal));
    let answer = opened
        .hello("linear", &team_digest(&key(), &linear()))
        .await;
    assert_eq!(refusal(&answer), Some(Refusal::UnknownServer));
    let digest = built_in_digest(&key(), &tools(PERSON, true));
    assert_eq!(opened.hello(PERSON, &digest).await, Answer::Accepted);
    assert!(opened.opened().is_empty());
}

#[tokio::test]
async fn spec_conn_008_call_gate_rereads_the_chat() {
    let team = Arc::new(Team {
        session: Mutex::new(TeamSession::Personal),
        opened: Mutex::new(Vec::new()),
        admitted: Mutex::new(Vec::new()),
    });
    let session = SessionId::new("conversation").unwrap();
    let personal = super::ChatGate {
        team: team.clone(),
        session: session.clone(),
        connector: None,
    };
    let connector = super::ChatGate {
        team: team.clone(),
        session,
        connector: Some(linear().connector),
    };
    use nessa_sdk::application::agent_execution::mcp_servers::CallGate;
    assert_eq!(personal.admit("tools/call").await, Ok(()));
    assert!(
        connector.admit("tools/list").await.is_err(),
        "a person's chat lists no team connector"
    );
    *team.session.lock().unwrap() = TeamSession::Team(vec![linear()]);
    assert!(
        personal.admit("tools/list").await.is_err(),
        "a chat moved to a team leaves its person's servers"
    );
    assert!(personal.admit("tools/call").await.is_err());
    assert_eq!(connector.admit("tools/list").await, Ok(()));
    assert!(
        team.admitted.lock().unwrap().is_empty(),
        "a listing asks no connector.use"
    );
    assert!(connector.admit("tools/call").await.is_err());
    assert_eq!(*team.admitted.lock().unwrap(), vec![linear().connector]);
    *team.session.lock().unwrap() = TeamSession::Team(Vec::new());
    assert!(
        connector.admit("tools/list").await.is_err(),
        "a detached connector lists nothing"
    );
}

#[tokio::test]
async fn spec_conn_008_unknown_reach_refused() {
    let opened = opened(Some(TeamSession::Unknown));
    let digest = built_in_digest(&key(), &tools(SHARED, false));
    let answer = opened.hello(SHARED, &digest).await;
    assert_eq!(refusal(&answer), Some(Refusal::Unavailable));
    let answer = opened
        .hello("linear", &team_digest(&key(), &linear()))
        .await;
    assert_eq!(refusal(&answer), Some(Refusal::Unavailable));
    assert!(opened.opened().is_empty());
}

#[tokio::test]
async fn spec_conn_008_person_built_in_rechecks_the_chat() {
    let opened = opened(Some(TeamSession::Personal));
    let (client, end) = tokio::io::duplex(1 << 16);
    let relay = opened.relay.clone();
    tokio::spawn(async move { relay.serve(end).await });
    let (from, mut to) = tokio::io::split(client);
    let mut from = tokio::io::BufReader::new(from);
    let hello = Hello {
        server: PERSON.into(),
        configuration: built_in_digest(&key(), &tools(PERSON, true)),
        session: opened.token.clone(),
    };
    write_line(&mut to, &hello).await.unwrap();
    assert_eq!(
        read_line::<Answer>(&mut from).await.unwrap(),
        Answer::Accepted
    );
    *opened.team.as_ref().unwrap().session.lock().unwrap() = TeamSession::Team(vec![linear()]);
    let call = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": "anything", "arguments": {}},
    });
    write_line(&mut to, &call).await.unwrap();
    let answer = read_line::<Value>(&mut from).await.unwrap();
    assert_eq!(answer["id"], 1);
    assert_eq!(answer["result"]["isError"], true, "{answer}");
}
