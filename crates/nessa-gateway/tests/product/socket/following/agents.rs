use super::*;
use async_trait::async_trait;
use crate::agents::{
    application::{NativeHooksAgent, NativeHooksChange},
    infrastructure::NativeHooksPreferences,
};
use crate::product::following::Agents;
use std::sync::atomic::AtomicUsize;
use nessa_gateway_follows::contract_tests::{whole_contract, SourceHarness};
use nessa_protocol::product::generated::{
    FollowsChanged, FollowsEnded, MAX_CONNECTION_FOLLOWS,
};

struct AgentsFixture {
    inner: SubscriptionFixture,
    hooks: Arc<NativeHooksPreferences>,
    on: AtomicBool,
    changes: AtomicUsize,
    _directory: TempDir,
}

impl AgentsFixture {
    async fn new() -> Self {
        let mut inner = SubscriptionFixture::new().await;
        let directory = tempfile::tempdir().unwrap();
        let hooks =
            NativeHooksPreferences::open(directory.path().join("hooks"), Arc::new(TestClock))
                .unwrap();
        inner.state = inner.state.clone().with_native_hooks(hooks.clone());
        let fixture = Self {
            inner,
            hooks,
            on: AtomicBool::new(false),
            changes: AtomicUsize::new(0),
            _directory: directory,
        };
        fixture.switch(false).await;
        fixture
    }

    async fn switch(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
        let request = self.changes.fetch_add(1, Ordering::SeqCst);
        self.hooks
            .set(NativeHooksChange {
                agent: NativeHooksAgent::named("claude").unwrap(),
                enabled: on,
                request_id: format!("request-{request}"),
                organization_id: "organization".into(),
                principal_id: "principal".into(),
                surface_id: "surface".into(),
                caller_kind: "user".into(),
            })
            .await
            .unwrap();
    }

    async fn followed(&self) -> Client {
        let mut client = self.inner.connect();
        assert_eq!(client.follow("agents").await["ok"], true);
        assert_eq!(claude(&client.told("agents").await), "off");
        client
    }
}

#[async_trait]
impl SourceHarness for AgentsFixture {
    type Source = Agents;

    async fn follow(&self) -> Agents {
        Agents::new(&self.inner.state)
    }

    fn caller(&self) -> AuthenticatedSession {
        self.inner.session.clone()
    }

    async fn change(&self) -> String {
        let on = !self.on.load(Ordering::SeqCst);
        self.switch(on).await;
        format!("\"claude\":\"{}\"", if on { "on" } else { "off" })
    }
}

impl Client {
    async fn follow(&mut self, follow: &str) -> Value {
        self.ask("agents.follow", json!({"followId": follow})).await
    }

    async fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = Uuid::new_v4().to_string();
        self.send(&request, method, params);
        self.reply(&request).await.0
    }

    async fn told(&mut self, follow: &str) -> Value {
        loop {
            let message = self.next().await;
            if message["type"] == "event" && message["payload"]["followId"] == follow {
                return message;
            }
        }
    }

    async fn nothing_told(&mut self, follow: &str) {
        let until = Instant::now() + QUIET;
        while let Ok(Some(message)) = timeout_at(until, self.output.recv()).await {
            let Message::Text(text) = message else {
                continue;
            };
            let message: Value = serde_json::from_str(&text).unwrap();
            assert_ne!(message["payload"]["followId"], follow, "{message}");
        }
    }
}

fn claude(told: &Value) -> &str {
    assert_eq!(told["event"], "follows.changed", "{told}");
    told["payload"]["change"]["nativeHooks"]["claude"]
        .as_str()
        .unwrap()
}

fn refusal(told: &Value) -> String {
    assert_eq!(told["event"], "follows.ended", "{told}");
    let ended: FollowsEnded = serde_json::from_value(told["payload"].clone()).unwrap();
    assert!(!ended.again, "{told}");
    ended.refusal.unwrap().code
}

#[tokio::test]
async fn spec_follow_022_the_agents_keep_what_every_source_promises() {
    whole_contract(&AgentsFixture::new().await).await;
}

#[tokio::test]
async fn spec_follow_022_as_they_are_listed_and_again_only_when_they_change() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    fixture.switch(true).await;
    let on = client.told("agents").await;
    assert_eq!(claude(&on), "on");
    let listed = fixture.inner.call("agents.list", json!({})).await;
    assert_eq!(on["payload"]["change"], listed["payload"]);
    let told: FollowsChanged = serde_json::from_value(on["payload"].clone()).unwrap();
    assert_eq!((told.whole, told.more, told.place), (Some(true), None, None));
    serde_json::from_value::<AgentsListResult>(told.change.unwrap()).unwrap();
    fixture.switch(true).await;
    client.nothing_told("agents").await;
    fixture.switch(false).await;
    assert_eq!(claude(&client.told("agents").await), "off");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_review_notices_and_follows_share_one_numbering() {
    let fixture = SubscriptionFixture::new().await;
    let (_rules, board) = open_rules();
    let state = fixture.state.clone().with_permission_rules(board.clone());
    let mut client = connect(state, &fixture.session);
    let snapshot = client.next().await;
    assert_eq!(snapshot["event"], product_event::PERMISSION_REVIEW_WAITING);
    assert_eq!(snapshot["seq"], CHALLENGE_EVENT_SEQUENCE + 1);
    client.send("follow", "agents.follow", json!({"followId": "agents"}));
    let told = client.told("agents").await;
    assert_eq!(told["seq"], CHALLENGE_EVENT_SEQUENCE + 2, "{told}");
    board.waiting(&ReviewNotice {
        conversation_id: fixture.id.to_string(),
        execution_id: ExecutionId::new("turn").unwrap(),
        permission_id: PermissionId::new("waiting").unwrap(),
        tool: "Bash".into(),
    });
    let changed = loop {
        let message = client.next().await;
        if message["type"] == "event" {
            break message;
        }
    };
    assert_eq!(changed["event"], product_event::PERMISSION_REVIEW_WAITING);
    assert_eq!(changed["seq"], CHALLENGE_EVENT_SEQUENCE + 3, "{changed}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_stopped_follow_says_nothing_more() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    grants(&fixture.inner.authority, &["server.read"]);
    let stop = json!({"followId": "agents"});
    let stopped = client.ask("follows.stop", stop.clone()).await;
    assert_eq!((&stopped["ok"], &stopped["payload"]), (&json!(true), &json!({})));
    fixture.switch(true).await;
    client.nothing_told("agents").await;
    assert_eq!(client.ask("follows.stop", stop).await["ok"], true);
    assert_eq!(client.follow("agents").await["ok"], true);
    assert_eq!(claude(&client.told("agents").await), "on");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_slow_client_gets_the_newest() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    tokio::time::pause();
    fixture.inner.stall(&mut client).await;
    fixture.switch(true).await;
    tokio::time::sleep(Duration::from_millis(1)).await;
    for on in [false, true, false, true, false] {
        fixture.switch(on).await;
    }
    client.gate.open();
    assert_eq!(claude(&client.told("agents").await), "on");
    assert_eq!(claude(&client.told("agents").await), "off");
    tokio::time::resume();
    client.nothing_told("agents").await;
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_client_that_takes_nothing_follows_again() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    tokio::time::pause();
    fixture.inner.stall(&mut client).await;
    fixture.switch(true).await;
    tokio::time::sleep(Duration::from_millis(SUBSCRIPTION_DELIVERY_TIMEOUT_MS + 1)).await;
    client.gate.open();
    let ended = client.told("agents").await;
    assert_eq!(ended["event"], "follows.ended", "{ended}");
    assert_eq!(ended["payload"], json!({"followId": "agents", "again": true}));
    client.close().await;
}

#[tokio::test]
async fn spec_follow_022_changed_agents_leave_the_chat_list_alone() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    let list = client.ask("conversation.subscribeList", json!({})).await;
    let list = list["payload"]["subscriptionId"].as_str().unwrap();
    client.until(list, |_| true).await;
    for on in [true, false] {
        fixture.switch(on).await;
        client.told("agents").await;
    }
    client.quiet(list).await;
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_follow_ends_with_its_connection() {
    let fixture = AgentsFixture::new().await;
    let held = fixture.hooks.readers();
    let client = fixture.followed().await;
    assert!(fixture.hooks.readers() > held);
    client.close().await;
    timeout(EXPECTED, async {
        while fixture.hooks.readers() != held {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn spec_follow_022_whoever_may_list_the_agents_may_follow_them() {
    let fixture = AgentsFixture::new().await;
    for (action, allowed) in [
        ("server.read", true),
        ("conversation.write", false),
        ("conversation.read", false),
    ] {
        grants(&fixture.inner.authority, &[action]);
        let listed = fixture.inner.call("agents.list", json!({})).await;
        assert_eq!(listed["ok"], allowed, "{action} {listed}");
        let mut client = fixture.inner.connect();
        client.follow("agents").await;
        let told = client.told("agents").await;
        if allowed {
            assert_eq!(told["payload"]["change"], listed["payload"]);
        } else {
            assert_eq!(refusal(&told), listed["error"]["code"]);
        }
        client.close().await;
    }
}

#[tokio::test]
async fn spec_follow_022_access_that_is_taken_away_ends_the_follow() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    grants(&fixture.inner.authority, &["conversation.write"]);
    fixture.switch(true).await;
    assert_eq!(refusal(&client.told("agents").await), "forbidden");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_bad_ask_and_one_follow_too_many_are_refused() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.inner.connect();
    for params in [
        json!({}),
        json!({"followId": ""}),
        json!({"followId": "x".repeat(65)}),
        json!({"followId": "a", "after": "somewhere"}),
    ] {
        let refused = client.ask("agents.follow", params.clone()).await;
        assert_eq!(refused["error"]["code"], "invalid_request", "{params}");
    }
    let refused = client.ask("follows.stop", json!({})).await;
    assert_eq!(refused["error"]["code"], "invalid_request");
    for follow in 0..MAX_CONNECTION_FOLLOWS {
        assert_eq!(client.follow(&follow.to_string()).await["ok"], true);
    }
    let twice = client.follow("0").await;
    assert_eq!(twice["error"]["code"], "invalid_request");
    let refused = client.follow("one more").await;
    assert_eq!(refused["error"]["code"], "follow_limit_reached");
    client.ask("follows.stop", json!({"followId": "0"})).await;
    assert_eq!(client.follow("one more").await["ok"], true);
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_who_asks_and_never_listens_loses_the_connection() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.inner.connect();
    tokio::time::pause();
    fixture.inner.stall(&mut client).await;
    for ask in 0..=4 * MAX_CONNECTION_FOLLOWS {
        let stop = json!({"followId": "nothing"});
        client.send(&ask.to_string(), "follows.stop", stop);
    }
    tokio::time::sleep(Duration::from_millis(1)).await;
    client.gate.open();
    timeout(EXPECTED, client.socket).await.unwrap().unwrap();
}
