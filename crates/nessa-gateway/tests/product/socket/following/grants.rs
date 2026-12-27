use super::*;
use crate::conversation::application::ShareGrantTransition;
use crate::conversation::domain::{Capabilities, ShareAccess};
use async_trait::async_trait;
use nessa_gateway_follows::contract_tests::{log_contract, LogHarness, SourceHarness};
use nessa_gateway_people::Grants;
use tokio::sync::Mutex as AsyncMutex;

const PEER: [&str; 4] = [
    "sessions.history",
    "artifacts.read",
    "machines.read",
    "agents.read",
];

async fn shared() -> SubscriptionFixture {
    SubscriptionFixture::new()
        .await
        .with_devices(this_device(true))
}

fn read() -> ShareGrantTransition {
    ShareGrantTransition::Grant(ShareAccess::read())
}

struct Log(AsyncMutex<SubscriptionFixture>, AuthenticatedSession);

#[async_trait]
impl SourceHarness for Log {
    type Source = Grants;

    async fn follow(&self) -> Grants {
        let kept = self
            .0
            .lock()
            .await
            .state
            .reads
            .passive_read
            .clone()
            .map(|(receivers, _, grants)| (receivers, grants));
        Grants::new(kept)
    }

    fn caller(&self) -> AuthenticatedSession {
        self.1.clone()
    }

    async fn change(&self) -> String {
        let fixture = self.0.lock().await;
        let id = fixture.create().await;
        fixture.grant_on(&id, read()).await;
        id.to_string()
    }
}

#[async_trait]
impl LogHarness for Log {
    async fn replace_the_store(&self) {
        *self.0.lock().await = shared().await;
    }

    async fn change_the_reach(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn spec_follow_028_what_is_shared_with_a_gateway_keeps_what_every_source_promises() {
    let fixture = shared().await;
    let session = fixture.session.clone();
    log_contract(&Log(AsyncMutex::new(fixture), session)).await;
}

impl Client {
    async fn follow_grants(&mut self, follow: &str, after: Option<&Value>) -> Value {
        let mut ask = json!({"followId": follow});
        if let Some(after) = after {
            ask["after"] = after.clone();
        }
        self.ask("grants.follow", ask).await
    }

    async fn grant_told(&mut self, follow: &str) -> Value {
        let told = self.told(follow).await;
        assert_eq!(told["event"], "follows.changed", "{told}");
        told["payload"].clone()
    }
}

#[tokio::test]
async fn spec_follow_028_a_paired_gateway_is_told_each_grant_and_goes_on_after_a_cut() {
    let fixture = shared().await;
    let second = fixture.create().await;
    fixture.grant_to(read()).await;
    let (id, session) = (json!(fixture.id.to_string()), fixture.session.clone());
    let mut fixture = fixture.signed_in_as_peer(&PEER).await;
    let peer = std::mem::replace(&mut fixture.session, session);

    let mut client = connect(fixture.state.clone(), &peer);
    assert_eq!(client.follow_grants("grants", None).await["ok"], true);
    let start = client.grant_told("grants").await;
    assert_eq!(start["whole"], true, "{start}");
    assert_eq!(start["change"]["sessionId"], id, "{start}");
    assert_eq!(start["change"]["grant"]["capabilities"], "read", "{start}");
    let first = start["change"]["grant"]["policyRevision"].clone();

    let more = ShareAccess::new(Capabilities::comment(), None).unwrap();
    fixture.grant_to(ShareGrantTransition::Grant(more)).await;
    let changed = client.grant_told("grants").await;
    assert!(changed["whole"].is_null(), "{changed}");
    let grant = &changed["change"]["grant"];
    assert_eq!(grant["capabilities"], "read+comment", "{changed}");
    assert_ne!(grant["revision"], first, "{changed}");
    let place = changed["place"].clone();
    client.close().await;

    fixture.grant_to(ShareGrantTransition::Revoke).await;
    fixture.grant_on(&second, read()).await;
    let mut client = connect(fixture.state.clone(), &peer);
    client.follow_grants("again", Some(&place)).await;
    let revoked = client.grant_told("again").await;
    assert!(revoked["whole"].is_null(), "{revoked}");
    assert_eq!(revoked["change"], json!({"sessionId": id}));
    let given = client.grant_told("again").await;
    assert_eq!(given["change"]["sessionId"], second.to_string());
    let place = given["place"].clone();
    client.follow_grants("caught-up", Some(&place)).await;
    let quiet = client.grant_told("caught-up").await;
    assert!(quiet["whole"].is_null() && quiet["change"].is_null());
    assert_eq!(quiet["place"], place);
    client
        .follow_grants("foreign", Some(&json!("elsewhere:1")))
        .await;
    let over = client.grant_told("foreign").await;
    assert_eq!(over["whole"], true, "{over}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_028_only_a_paired_gateway_follows_and_only_while_it_is_let_in() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    client.follow_grants("mine", None).await;
    let told = client.told("mine").await;
    assert_eq!(refusal(&told), "not_supported");
    client.close().await;

    let fixture = fixture.with_devices(Devices::new(&[]));
    let mut client = fixture.connect();
    client.follow_grants("mine", None).await;
    let told = client.told("mine").await;
    assert_eq!(refusal(&told), "not_allowed");
    client.close().await;

    let policy = nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new();
    let feed = super::issues::phone_feed(Arc::new(policy.unwrap())).await;
    let mut client = connect(feed.state.clone(), &feed.phone.session);
    client.follow_grants("mine", None).await;
    let told = client.told("mine").await;
    assert_eq!(refusal(&told), "not_allowed");
    client.close().await;

    let fixture = fixture.with_devices(this_device(true));
    let session = fixture.session.clone();
    let mut fixture = fixture.signed_in_as_peer(&PEER).await;
    let peer = std::mem::replace(&mut fixture.session, session);
    let mut client = connect(fixture.state.clone(), &peer);
    client.follow_grants("grants", None).await;
    let start = client.grant_told("grants").await;
    assert_eq!(start["whole"], true, "{start}");
    grants(&fixture.authority, &["server.read"]);
    fixture.grant_to(read()).await;
    let told = client.told("grants").await;
    assert_eq!(refusal(&told), "not_signed_in");
    client.close().await;
}
