use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_desk::methods::names::WINDOW_FOLLOW_AGENT_TABS;
use nessa_gateway_desk::{AgentTabActivity, AgentTabsFeed, AgentTabsFollow};
use nessa_gateway_follows::{Followed, NotRead, Woken};
use nessa_gateway_frame::testing::person;
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, OpensFollows};
use nessa_product_values::{ErrorCode, SharedRefusal};
use serde_json::json;
use tokio::sync::watch;

struct FakeActivity {
    tabs: Arc<Mutex<Vec<String>>>,
    changes: watch::Sender<u64>,
}

impl FakeActivity {
    fn new(initial: Vec<String>) -> Self {
        let (changes, _) = watch::channel(0);
        Self {
            tabs: Arc::new(Mutex::new(initial)),
            changes,
        }
    }

    fn set(&self, next: Vec<String>) {
        *self.tabs.lock().unwrap() = next;
        self.changes.send_modify(|n| *n += 1);
    }
}

struct FakeFeed {
    tabs: Arc<Mutex<Vec<String>>>,
    changes: watch::Receiver<u64>,
}

#[async_trait]
impl AgentTabsFeed for FakeFeed {
    async fn changed(&mut self) -> Woken {
        match self.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    fn active_tabs(&self) -> Vec<String> {
        self.tabs.lock().unwrap().clone()
    }
}

impl AgentTabActivity for FakeActivity {
    fn watch(&self) -> Option<Box<dyn AgentTabsFeed>> {
        Some(Box::new(FakeFeed {
            tabs: Arc::clone(&self.tabs),
            changes: self.changes.subscribe(),
        }))
    }
}

fn ask(ids: &ConnectionIds) -> FollowAsk {
    FollowAsk {
        connection: ids.next(),
        session: person("alice", "acme"),
        person: PrincipalId::new("alice").unwrap(),
        app: None,
        method: WINDOW_FOLLOW_AGENT_TABS,
        params: json!({ "followId": "f1" }),
    }
}

#[tokio::test]
async fn follows_sorted_active_tabs_and_wakes_on_change() {
    let ids = ConnectionIds::default();
    let activity = Arc::new(FakeActivity::new(vec![
        "web:2".to_owned(),
        "web:1".to_owned(),
    ]));
    let opener = AgentTabsFollow::new(Some(activity.clone()));
    let mut ready = opener.open(ask(&ids)).unwrap();
    let caller = FollowCaller::unguarded(person("alice", "acme"));

    let initial = ready.source.read(&caller, None).await.unwrap();
    assert_eq!(
        initial.changes[0].change,
        json!({ "tabs": ["web:1", "web:2"] })
    );

    activity.set(vec!["web:3".to_owned()]);
    assert!(matches!(ready.source.changed().await, Woken::Changed));
    let updated = ready.source.read(&caller, None).await.unwrap();
    assert_eq!(updated.changes[0].change, json!({ "tabs": ["web:3"] }));
}

#[tokio::test]
async fn unconfigured_activity_opens_and_refuses_on_read() {
    let ids = ConnectionIds::default();
    let opener = AgentTabsFollow::new(None);
    let mut ready = opener.open(ask(&ids)).unwrap();
    let caller = FollowCaller::unguarded(person("alice", "acme"));

    assert_eq!(
        ready.source.read(&caller, None).await.err(),
        Some(NotRead::Refused(SharedRefusal::NotSupported.into()))
    );
    assert!(matches!(ready.source.changed().await, Woken::Closed));
    assert_eq!(SharedRefusal::NotSupported.code(), "not_supported");
}
