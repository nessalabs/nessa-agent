use std::sync::Arc;

use nessa_auth::application::ports::Clock;
use nessa_catalog::application::CatalogSnapshot;
use nessa_contract_machines::methods::names::AGENTS_FOLLOW;
use nessa_contract_machines::shapes::AgentsListResult;
use nessa_gateway_follows::{Followed, NotRead, Woken};
use nessa_gateway_frame::testing::person;
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, OpensFollows};
use nessa_gateway_machines::agent_programs::{Agents, AgentsFollow, AgentsListing, ShownAgents};
use nessa_gateway_machines::agents::application::{NativeHooksAgent, NativeHooksChange};
use nessa_gateway_machines::agents::infrastructure::NativeHooksPreferences;
use nessa_product_values::shapes::NativeHooksChoice;
use nessa_product_values::{ErrorCode, SharedRefusal};
use serde_json::json;

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        1
    }
}

struct BrokenListing;

impl AgentsListing for BrokenListing {
    fn list(&self, _: &CatalogSnapshot) -> Result<AgentsListResult, String> {
        Err("broken".into())
    }
}

fn empty_listing() -> AgentsListResult {
    serde_json::from_value(json!({
        "items": [],
        "defaultAgent": "claude",
        "nativeHooks": { "claude": "off", "codex": "off" },
        "catalog": { "revision": 1, "source": "baseline", "overrideState": "none" },
        "snapshotId": 1,
        "gatewayEpoch": "0123456789abcdef0123456789abcdef",
        "launchSources": [],
        "runtimes": []
    }))
    .unwrap()
}

fn ask(method: &'static str, params: serde_json::Value) -> FollowAsk {
    let session = person("user-1", "org-1");
    FollowAsk {
        connection: ConnectionIds::default().next(),
        person: session.context().principal_id().clone(),
        session,
        app: None,
        method,
        params,
    }
}

#[tokio::test]
async fn open_and_read_agents_picture() {
    let shown = ShownAgents {
        listing: Some(Arc::new(empty_listing())),
        ..Default::default()
    };
    let opener = AgentsFollow::new(shown);
    assert_eq!(opener.methods(), &[AGENTS_FOLLOW]);

    let mut ready = opener
        .open(ask(AGENTS_FOLLOW, json!({ "followId": "a1" })))
        .unwrap();
    assert_eq!(ready.follow_id, "a1");
    assert!(ready.after.is_none());
    assert!(ready.check.is_none());

    let caller = FollowCaller::unguarded(person("user-1", "org-1"));
    let read = ready.source.read(&caller, None).await.unwrap();
    assert!(read.start);
    assert_eq!(read.changes.len(), 1);
    let listed: AgentsListResult =
        serde_json::from_value(read.changes[0].change.clone()).unwrap();
    assert_eq!(listed.native_hooks.claude, NativeHooksChoice::Off);
}

#[test]
fn open_rejects_bad_params_and_wrong_method() {
    let opener = AgentsFollow::new(ShownAgents::default());
    assert_eq!(
        opener
            .open(ask("other.follow", json!({ "followId": "a1" })))
            .err(),
        Some(SharedRefusal::NotSupported.code())
    );
    assert_eq!(
        opener.open(ask(AGENTS_FOLLOW, json!({}))).err(),
        Some(SharedRefusal::InvalidRequest.code())
    );
    assert_eq!(
        opener
            .open(ask(
                AGENTS_FOLLOW,
                json!({ "followId": "a1", "after": "p1" })
            ))
            .err(),
        Some(SharedRefusal::InvalidRequest.code())
    );
}

#[tokio::test]
async fn read_maps_unconfigured_and_unavailable_listings() {
    let session = person("user-1", "org-1");

    let mut unconfigured = Agents::new(ShownAgents::default());
    assert_eq!(
        unconfigured.read(&session, None).await.err(),
        Some(NotRead::Refused(SharedRefusal::NotSupported.into()))
    );

    let mut broken = Agents::new(ShownAgents {
        listing: Some(Arc::new(BrokenListing)),
        ..Default::default()
    });
    assert_eq!(
        broken.read(&session, None).await.err(),
        Some(NotRead::Again(Some(SharedRefusal::Unavailable.into())))
    );
}

#[tokio::test]
async fn changed_wakes_when_native_hooks_change() {
    let dir = tempfile::tempdir().unwrap();
    let hooks =
        NativeHooksPreferences::open(dir.path().join("hooks"), Arc::new(FixedClock)).unwrap();
    let shown = ShownAgents {
        listing: Some(Arc::new(empty_listing())),
        native_hooks: Some(hooks.clone()),
        ..Default::default()
    };
    let mut source = Agents::new(shown);
    let session = person("user-1", "org-1");
    let before = source.read(&session, None).await.unwrap();
    assert_eq!(
        before.changes[0].change.native_hooks.claude,
        NativeHooksChoice::On
    );

    hooks
        .set(NativeHooksChange {
            agent: NativeHooksAgent::named("claude").unwrap(),
            enabled: false,
            request_id: "req-1".into(),
            organization_id: "org-1".into(),
            principal_id: "user-1".into(),
            surface_id: "surface-1".into(),
            caller_kind: "person".into(),
        })
        .await
        .unwrap();

    assert_eq!(source.changed().await, Woken::Changed);
    let after = source.read(&session, None).await.unwrap();
    assert_eq!(
        after.changes[0].change.native_hooks.claude,
        NativeHooksChoice::Off
    );
}
