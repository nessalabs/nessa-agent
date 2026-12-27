use super::*;
use crate::product::following::MeteredFollowSource;
use async_trait::async_trait;
use nessa_catalog::application::CatalogSnapshot;
use nessa_contract_desk::shapes::FollowsChanged;
use nessa_contract_machines::shapes::AgentsListResult;
use nessa_gateway_follows::contract_tests::{whole_contract, SourceHarness};
use nessa_gateway_follows::{Followed, Limits, Place};
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, FollowOpeners};
use nessa_gateway_machines::agent_programs::{Agents, AgentsFollow, AgentsListing, ShownAgents};
use nessa_gateway_machines::agents::{
    application::{NativeHooksAgent, NativeHooksChange},
    infrastructure::NativeHooksPreferences,
};
use nessa_product_values::limits::MAX_CONNECTION_FOLLOWS;
use std::sync::atomic::AtomicUsize;

struct AgentsFixture {
    inner: SubscriptionFixture,
    shown: ShownAgents,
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
        let shown = ShownAgents {
            listing: Some(Arc::new(composed_catalog())),
            ..choosing(hooks.clone())
        };
        inner.state = answering_agents(inner.state.clone(), shown.clone(), Arc::new(APerson));
        let fixture = Self {
            inner,
            shown,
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
        assert_eq!(client.follow_agents("agents").await["ok"], true);
        assert_eq!(claude(&client.told("agents").await), "off");
        client
    }
}

#[async_trait]
impl SourceHarness for AgentsFixture {
    type Source = Agents;

    async fn follow(&self) -> Agents {
        Agents::new(self.shown.clone())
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

fn claude(told: &Value) -> &str {
    assert_eq!(told["event"], "follows.changed", "{told}");
    told["payload"]["change"]["nativeHooks"]["claude"]
        .as_str()
        .unwrap()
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
    assert_eq!(
        (told.whole, told.more, told.place),
        (Some(true), None, None)
    );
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
    assert_eq!(
        snapshot["event"],
        nessa_contract_sessions::events::REVIEWS_WAITING_CHANGED
    );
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
    assert_eq!(
        changed["event"],
        nessa_contract_sessions::events::REVIEWS_WAITING_CHANGED
    );
    assert_eq!(changed["seq"], CHALLENGE_EVENT_SEQUENCE + 3, "{changed}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_023_a_stopped_follow_says_nothing_more() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    grants(&fixture.inner.authority, &["machines.read", "agents.read"]);
    let stop = json!({"followId": "agents"});
    let stopped = client.ask("follows.stop", stop.clone()).await;
    assert_eq!(
        (&stopped["ok"], &stopped["payload"]),
        (&json!(true), &json!({}))
    );
    fixture.switch(true).await;
    client.nothing_told("agents").await;
    assert_eq!(client.ask("follows.stop", stop).await["ok"], true);
    assert_eq!(client.follow_agents("agents").await["ok"], true);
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
    tokio::time::sleep(Duration::from_millis(FOLLOW_WRITE_MS + 1)).await;
    client.gate.open();
    let ended = client.told("agents").await;
    assert_eq!(ended["event"], "follows.ended", "{ended}");
    assert_eq!(
        ended["payload"],
        json!({"followId": "agents", "again": true})
    );
    client.close().await;
}

struct BrokenListing;

impl AgentsListing for BrokenListing {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        Err("broken".into())
    }
}

#[tokio::test]
async fn spec_follow_022_agents_that_can_not_be_listed_now_are_asked_for_again() {
    let mut fixture = AgentsFixture::new().await;
    let shown = ShownAgents {
        listing: Some(Arc::new(BrokenListing)),
        ..Default::default()
    };
    fixture.inner.state = fixture
        .inner
        .state
        .clone()
        .with_shown_agents(Arc::new(MachinesAgents(shown.clone())))
        .with_follow_openers(FollowOpeners::new().and(Arc::new(AgentsFollow::new(shown))));
    let mut client = fixture.inner.connect();
    assert_eq!(client.follow_agents("agents").await["ok"], true);
    let told = client.told("agents").await;
    assert_eq!(told["event"], "follows.ended", "{told}");
    let ended: FollowsEnded = serde_json::from_value(told["payload"].clone()).unwrap();
    assert!(ended.again, "{told}");
}

#[tokio::test]
async fn spec_follow_022_a_gateway_without_agents_says_so_for_good() {
    let mut fixture = AgentsFixture::new().await;
    fixture.inner.state = fixture
        .inner
        .state
        .clone()
        .with_shown_agents(Arc::new(
            crate::product::shown_agents::stand_in::ListedAgents::default(),
        ))
        .with_follow_openers(
            FollowOpeners::new().and(Arc::new(AgentsFollow::new(ShownAgents::default()))),
        );
    let mut client = fixture.inner.connect();
    assert_eq!(client.follow_agents("agents").await["ok"], true);
    assert_eq!(refusal(&client.told("agents").await), "not_supported");
}

#[tokio::test]
async fn spec_follow_022_many_followers_read_the_agents_in_turn() {
    let fixture = AgentsFixture::new().await;
    let turns = fixture.inner.state.admission.requests().clone();
    let ready = fixture
        .inner
        .state
        .follow_openers
        .open(FollowAsk {
            connection: ConnectionIds::default().next(),
            person: fixture.inner.session.context().principal_id().clone(),
            session: fixture.inner.session.clone(),
            app: None,
            method: nessa_contract_machines::methods::names::AGENTS_FOLLOW,
            params: json!({ "followId": "agents" }),
        })
        .unwrap()
        .unwrap();
    let mut source = MeteredFollowSource {
        state: fixture.inner.state.clone(),
        source: ready.source,
    };
    let caller = FollowCaller::unguarded(fixture.inner.session.clone());
    let all = u32::try_from(turns.available_permits()).unwrap();
    let taken = turns.acquire_many(all).await.unwrap();
    let mut read = Box::pin(source.read(&caller, None));
    assert!(futures_util::poll!(read.as_mut()).is_pending());
    drop(taken);
    assert!(read.await.is_ok());
}

#[test]
fn spec_follow_020_an_id_and_a_place_have_one_size_everywhere() {
    let wire: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .unwrap();
    let most = |name: &str| wire["$defs"][name]["maxLength"].as_u64().unwrap() as usize;
    assert_eq!(most("FollowId"), Limits::MOST_FOLLOW_ID_BYTES);
    assert_eq!(most("FollowPlace"), Place::MOST_BYTES);
}

#[tokio::test]
async fn spec_follow_022_changed_agents_leave_the_chat_list_alone() {
    let fixture = AgentsFixture::new().await;
    let mut client = fixture.followed().await;
    let list = client.follow_list(json!({})).await;
    for on in [true, false] {
        fixture.switch(on).await;
        client.told("agents").await;
    }
    client.list_rests(&list).await;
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
        ("agents.read", true),
        ("agents.change", false),
        ("machines.read", false),
    ] {
        grants(&fixture.inner.authority, &[action]);
        let listed = fixture.inner.call("agents.list", json!({})).await;
        assert_eq!(listed["ok"], allowed, "{action} {listed}");
        let mut client = fixture.inner.connect();
        client.follow_agents("agents").await;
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
    grants(&fixture.inner.authority, &["agents.change"]);
    fixture.switch(true).await;
    assert_eq!(refusal(&client.told("agents").await), "not_allowed");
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
        assert_eq!(client.follow_agents(&follow.to_string()).await["ok"], true);
    }
    let twice = client.follow_agents("0").await;
    assert_eq!(twice["error"]["code"], "invalid_request");
    let refused = client.follow_agents("one more").await;
    assert_eq!(refused["error"]["code"], "follow_limit_reached");
    assert_eq!(refused["error"]["applied"], "no");
    client.ask("follows.stop", json!({"followId": "0"})).await;
    assert_eq!(client.follow_agents("one more").await["ok"], true);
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
