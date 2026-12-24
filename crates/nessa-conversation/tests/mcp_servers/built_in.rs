//! A server the gateway serves itself, reached through the relay as a
//! configured server's stand-in reaches its server: admitted by its digest
//! and the conversation's grant, answering MCP, and stopping its calls when
//! a call is cancelled, its stand-in goes, or its grant is revoked.
use super::super::{
    built_in_digest, read_line, write_line, Answer, ConversationGrants, Hello, OsTokens, Refusal,
    Relay,
};
use super::MAX_BUILT_IN_LINE_BYTES;
use crate::mcp_servers::application::{BuiltInAnswer, BuiltInFuture, BuiltInServer};
use crate::mcp_servers::domain::ConfigurationKey;
use nessa_acp::sessions::StandInGrants;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::clock::RuntimeClock;
use nessa_mcp_client::McpServers;
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};
use tokio::sync::watch;

/// `echo` answers its arguments; `wait` answers once stopped. Says which
/// session each call was for, which calls were stopped, and which answers
/// were delivered or let go undelivered.
#[derive(Default)]
struct Fake {
    sessions: Mutex<Vec<String>>,
    stopped: Arc<Mutex<Vec<String>>>,
    delivered: Arc<Mutex<Vec<String>>>,
    let_go: Arc<Mutex<Vec<String>>>,
    revision: Mutex<String>,
}

type Names = Arc<Mutex<Vec<String>>>;

/// Records its name once the answer carrying it is gone, delivered or not.
struct Gone(String, Names);
impl Drop for Gone {
    fn drop(&mut self) {
        self.1.lock().unwrap().push(self.0.clone());
    }
}

fn marked(result: Value, name: String, delivered: &Names, let_go: &Names) -> BuiltInAnswer {
    let gone = Gone(name.clone(), let_go.clone());
    let delivered = delivered.clone();
    BuiltInAnswer {
        result,
        delivered: Some(Box::new(move || {
            delivered.lock().unwrap().push(name);
            drop(gone);
        })),
    }
}
impl BuiltInServer for Fake {
    fn name(&self) -> &str {
        "built-in"
    }
    fn configuration(&self) -> Vec<String> {
        vec![self.revision.lock().unwrap().clone()]
    }
    fn tools(&self) -> Vec<Value> {
        vec![json!({"name": "echo", "inputSchema": {"type": "object"}})]
    }
    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        mut stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        self.sessions
            .lock()
            .unwrap()
            .push(session.as_str().to_owned());
        let stopped = self.stopped.clone();
        let (delivered, let_go) = (self.delivered.clone(), self.let_go.clone());
        Box::pin(async move {
            if tool == "wait" {
                let _ = stop.wait_for(|stop| *stop).await;
                let name = arguments["name"].as_str().unwrap().to_owned();
                stopped.lock().unwrap().push(name.clone());
                let result = json!({"content": [], "isError": true});
                return marked(result, name, &delivered, &let_go);
            }
            let result =
                json!({"content": [{"type": "text", "text": arguments.to_string()}], "call": call});
            marked(result, tool, &delivered, &let_go)
        })
    }
}

fn key() -> ConfigurationKey {
    ConfigurationKey::new([3; 32])
}

struct Opened {
    fake: Arc<Fake>,
    grants: ConversationGrants,
    grant: Option<nessa_acp::sessions::StandInGrant>,
    token: String,
    relay: Arc<Relay>,
}

fn opened() -> Opened {
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new("conversation").unwrap());
    let token = grant.environment()[0].1.clone();
    let fake = Arc::new(Fake::default());
    let relay =
        Arc::new(Relay::new(Arc::new(servers), grants.clone(), key()).with_built_in(fake.clone()));
    Opened {
        fake,
        grants,
        grant: Some(grant),
        token,
        relay,
    }
}

struct Client {
    from: BufReader<ReadHalf<DuplexStream>>,
    to: WriteHalf<DuplexStream>,
    served: tokio::task::JoinHandle<()>,
}

impl Opened {
    /// A stand-in's connection, its hello said with `configuration` and
    /// `token`, and the relay's answer.
    async fn connect(&self, configuration: &str, token: &str) -> (Client, Answer) {
        let (client, server) = tokio::io::duplex(1 << 20);
        let relay = self.relay.clone();
        let served = tokio::spawn(async move { relay.serve(server).await });
        let (from, mut to) = tokio::io::split(client);
        let mut from = BufReader::new(from);
        let hello = Hello {
            server: "built-in".into(),
            configuration: configuration.into(),
            session: token.into(),
        };
        write_line(&mut to, &hello).await.unwrap();
        let answer = read_line::<Answer>(&mut from).await.unwrap();
        (Client { from, to, served }, answer)
    }

    async fn admitted(&self) -> Client {
        let digest = built_in_digest(&key(), self.fake.as_ref());
        let (client, answer) = self.connect(&digest, &self.token).await;
        assert_eq!(answer, Answer::Accepted);
        client
    }
}

impl Client {
    async fn send(&mut self, message: Value) {
        write_line(&mut self.to, &message).await.unwrap();
    }
    async fn next(&mut self) -> Option<Value> {
        let mut line = Vec::new();
        let read = self.from.read_until(b'\n', &mut line);
        tokio::time::timeout(Duration::from_secs(5), read)
            .await
            .expect("an answer in time")
            .unwrap();
        (!line.is_empty()).then(|| serde_json::from_slice(&line).unwrap())
    }
    async fn ask(&mut self, message: Value) -> Value {
        self.send(message).await;
        self.next().await.expect("an answer")
    }
}

/// Waits until `list` holds `names`.
async fn holds(list: &Mutex<Vec<String>>, names: &[&str]) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while list.lock().unwrap().as_slice() != names {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the answers are let go");
}

async fn stopped(fake: &Fake, names: &[&str]) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let mut stopped = fake.stopped.lock().unwrap().clone();
            stopped.sort();
            if stopped == names {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the calls are stopped");
}

#[tokio::test]
async fn a_built_in_server_answers_mcp_for_the_conversation_its_grant_names() {
    let opened = opened();
    let mut client = opened.admitted().await;
    let initialized = client
        .ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}}))
        .await;
    assert_eq!(initialized["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(initialized["result"]["serverInfo"]["name"], "built-in");
    assert!(initialized["result"]["capabilities"]["tools"].is_object());
    let listed = client
        .ask(json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list"}))
        .await;
    assert_eq!(listed["id"], "list");
    assert_eq!(listed["result"]["tools"][0]["name"], "echo");
    let called = client
        .ask(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "echo", "arguments": {"say": "hi"}}}))
        .await;
    assert_eq!(called["id"], 2);
    assert_eq!(called["result"]["content"][0]["text"], r#"{"say":"hi"}"#);
    assert_eq!(*opened.fake.sessions.lock().unwrap(), ["conversation"]);
    holds(&opened.fake.let_go, &["echo"]).await;
    assert_eq!(
        *opened.fake.delivered.lock().unwrap(),
        ["echo"],
        "a written answer is delivered"
    );
    let unknown = client
        .ask(json!({"jsonrpc": "2.0", "id": 3, "method": "resources/list"}))
        .await;
    assert_eq!(unknown["error"]["code"], -32601);
    let garbled = {
        client.to.write_all(b"not json\n").await.unwrap();
        client.next().await.unwrap()
    };
    assert_eq!(garbled["error"]["code"], -32700);
    let batch = client
        .ask(json!([{"jsonrpc": "2.0", "id": 4, "method": "ping"}]))
        .await;
    assert_eq!(batch["error"]["code"], -32600);
}

/// What each pinned agent asks, through the relay, is answered with a
/// revision that agent accepts (`scripts/agents/mcp-clients.json`).
#[tokio::test]
async fn a_built_in_server_answers_every_pinned_agent_with_a_revision_it_accepts() {
    let clients: Value =
        serde_json::from_str(include_str!("../../../../scripts/agents/mcp-clients.json")).unwrap();
    let opened = opened();
    for (agent, recorded) in clients["agents"].as_object().unwrap() {
        let asks = recorded["asks"].as_str().unwrap();
        let mut client = opened.admitted().await;
        let initialized = client
            .ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": asks}}))
            .await;
        let answered = &initialized["result"]["protocolVersion"];
        let accepted = recorded["accepts"] == "any"
            || recorded["accepts"].as_array().unwrap().contains(answered);
        assert!(accepted, "{agent} asks {asks} and is answered {answered}");
    }
}

#[tokio::test]
async fn a_cancelled_call_is_stopped_and_not_answered() {
    let opened = opened();
    let mut client = opened.admitted().await;
    client
        .send(json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "wait", "arguments": {"name": "seven"}}}))
        .await;
    client
        .send(json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 7}}))
        .await;
    stopped(&opened.fake, &["seven"]).await;
    // The next answer is the ping's: the cancelled call has none.
    let pong = client
        .ask(json!({"jsonrpc": "2.0", "id": 8, "method": "ping"}))
        .await;
    assert_eq!(pong["id"], 8);
    holds(&opened.fake.let_go, &["seven"]).await;
    assert!(
        opened.fake.delivered.lock().unwrap().is_empty(),
        "an answer its caller cancelled is let go undelivered"
    );
}

#[tokio::test]
async fn a_stand_in_gone_or_a_grant_revoked_stops_every_call_and_ends_the_connection() {
    let mut opened = opened();
    let mut gone = opened.admitted().await;
    gone.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "wait", "arguments": {"name": "gone"}}}))
        .await;
    let _ = gone
        .ask(json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}))
        .await;
    // The harness closing its input: the stand-in passes that on.
    gone.to.shutdown().await.unwrap();
    stopped(&opened.fake, &["gone"]).await;

    let mut revoked = opened.admitted().await;
    revoked
        .send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "wait", "arguments": {"name": "revoked"}}}))
        .await;
    let _ = revoked
        .ask(json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}))
        .await;
    drop(opened.grant.take());
    stopped(&opened.fake, &["gone", "revoked"]).await;
    assert_eq!(revoked.next().await, None, "the connection ends");
    tokio::time::timeout(Duration::from_secs(5), revoked.served)
        .await
        .expect("served to its end")
        .unwrap();
    // A revoked grant admits nothing more.
    let digest = built_in_digest(&key(), opened.fake.as_ref());
    let (_, answer) = opened.connect(&digest, &opened.token).await;
    assert!(matches!(
        answer,
        Answer::Refused {
            reason: Refusal::UnknownSession,
            ..
        }
    ));
    let _ = opened.grants;
}

#[tokio::test]
async fn a_stand_in_handed_out_for_another_configuration_or_line_too_long_is_turned_away() {
    let opened = opened();
    let stale = built_in_digest(&key(), opened.fake.as_ref());
    *opened.fake.revision.lock().unwrap() = "next".into();
    let (_, answer) = opened.connect(&stale, &opened.token).await;
    assert!(matches!(
        answer,
        Answer::Refused {
            reason: Refusal::ConfigurationChanged,
            ..
        }
    ));
    let (_, answer) = opened
        .connect(
            &built_in_digest(&key(), opened.fake.as_ref()),
            "no-such-token",
        )
        .await;
    assert!(matches!(
        answer,
        Answer::Refused {
            reason: Refusal::UnknownSession,
            ..
        }
    ));

    let mut client = opened.admitted().await;
    client
        .to
        .write_all(&vec![b' '; MAX_BUILT_IN_LINE_BYTES + 1])
        .await
        .unwrap();
    assert_eq!(client.next().await, None, "the connection ends");
}

#[tokio::test]
async fn a_built_in_server_with_skills_serves_sep2640_and_binds_its_digest() {
    use nessa_agent_domain::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile, EXTENSION};

    struct WithSkills {
        catalog: SkillCatalog,
    }
    impl BuiltInServer for WithSkills {
        fn name(&self) -> &str {
            "with-skills"
        }
        fn configuration(&self) -> Vec<String> {
            vec!["v1".into()]
        }
        fn tools(&self) -> Vec<Value> {
            vec![]
        }
        fn skills(&self) -> Option<&SkillCatalog> {
            Some(&self.catalog)
        }
        fn call(
            &self,
            _: &SessionId,
            _: String,
            _: String,
            _: Value,
            _: watch::Receiver<bool>,
        ) -> BuiltInFuture {
            Box::pin(async { json!({"content": []}).into() })
        }
    }

    let make = |body: &str| {
        Arc::new(WithSkills {
            catalog: SkillCatalog::new(vec![SkillDefinition {
                skill_path: "demo".to_owned(),
                files: vec![SkillFile::markdown(
                    "SKILL.md",
                    format!("---\nname: demo\ndescription: Demo skill.\n---\n\n{body}\n"),
                )],
            }])
            .unwrap(),
        })
    };

    // Changing skill content changes built_in_digest automatically.
    let v1 = make("First version");
    let v2 = make("Second version");
    assert_ne!(
        built_in_digest(&key(), v1.as_ref()),
        built_in_digest(&key(), v2.as_ref())
    );

    // BuiltInServer with skills serves SEP-2640 through built_in::serve on all platforms.
    #[cfg(unix)]
    let (served_server, expected_uri, expected_ref_uri, expected_ref_needle) = {
        use crate::mcp_servers::conversation_tools::ConversationTools;
        let agents: Arc<dyn BuiltInServer> = ConversationTools::new(std::sync::Arc::new(
            nessa_types::agents::AgentRegistry::compiled(),
        ));
        (
            agents,
            "skill://nessa-agents/SKILL.md",
            "skill://nessa-agents/references/workflows.md",
            "arrange_window",
        )
    };
    #[cfg(not(unix))]
    let (served_server, expected_uri, expected_ref_uri, expected_ref_needle) = (
        v1 as Arc<dyn BuiltInServer>,
        "skill://demo/SKILL.md",
        "skill://demo/SKILL.md",
        "First version",
    );

    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new("session-agents").unwrap());
    let token = grant.environment()[0].1.clone();
    let relay = Arc::new(
        Relay::new(Arc::new(servers), grants.clone(), key()).with_built_in(served_server.clone()),
    );
    let digest = built_in_digest(&key(), served_server.as_ref());
    let (client, server) = tokio::io::duplex(1 << 20);
    let served = tokio::spawn(async move { relay.serve(server).await });
    let (from, mut to) = tokio::io::split(client);
    let mut from = BufReader::new(from);
    let hello = Hello {
        server: served_server.name().to_owned(),
        configuration: digest,
        session: token,
    };
    write_line(&mut to, &hello).await.unwrap();
    assert_eq!(
        read_line::<Answer>(&mut from).await.unwrap(),
        Answer::Accepted
    );
    let mut client = Client { from, to, served };

    let init = client
        .ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2026-07-28"}}))
        .await;
    assert_eq!(init["result"]["protocolVersion"], "2026-07-28");
    assert_eq!(
        init["result"]["capabilities"]["extensions"][EXTENSION]["directoryRead"],
        json!(true)
    );

    let listed = client
        .ask(json!({"jsonrpc": "2.0", "id": 2, "method": "skills/list", "params": {}}))
        .await;
    assert_eq!(listed["result"]["skills"][0]["uri"], expected_uri);

    let read_ref = client
        .ask(json!({"jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": {"uri": expected_ref_uri}}))
        .await;
    assert!(read_ref["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains(expected_ref_needle));

    let missing = client
        .ask(json!({"jsonrpc": "2.0", "id": 4, "method": "skills/get", "params": {"uri": "skill://nope/SKILL.md"}}))
        .await;
    assert_eq!(missing["error"]["code"], -32602);

    client.to.shutdown().await.unwrap();
    drop(client.from);
    tokio::time::timeout(Duration::from_secs(5), client.served)
        .await
        .expect("served to its end")
        .unwrap();
    let _ = grant;
}
