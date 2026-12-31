use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_desk::methods::names::REMINDERS_FOLLOW;
use nessa_contract_desk::methods::{RemindersDelete, RemindersList, RemindersSet};
use nessa_gateway_desk::{MayNotSee, ReminderFollows, RemindersArea, SeesChats};
use nessa_gateway_frame::testing::{admitted_on, ask, owner_on, person, StandInConnection};
use nessa_gateway_frame::{AdmittedAs, Caller, ConnectionIds, FollowAsk, OpensFollows};
use nessa_reminders::PeoplesReminders;
use nessa_reminders_store::{CedarReminderPolicy, SqlReminders};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};
use tempfile::TempDir;

const CHAT: &str = "10000000-0000-4000-8000-000000000001";
const NOT_THEIRS: &str = "10000000-0000-4000-8000-000000000002";

const DELETED_MEANWHILE: &str = "10000000-0000-4000-8000-000000000003";

#[derive(Default)]
struct OnlyOneChat(AtomicBool);

#[async_trait]
impl SeesChats for OnlyOneChat {
    async fn may_see(&self, _: &Caller, chat: &ConversationId) -> Result<(), MayNotSee> {
        match chat.to_string().as_str() {
            CHAT => Ok(()),
            DELETED_MEANWHILE if !self.0.swap(true, Ordering::Relaxed) => Ok(()),
            _ => Err(MayNotSee::NoSuchChat),
        }
    }
}

struct Desk {
    _folder: TempDir,
    follows: ReminderFollows,
    area: Arc<RemindersArea>,
    ids: ConnectionIds,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = SqlReminders::open(&private.join("reminders.sqlite3")).unwrap();
    let policy = CedarReminderPolicy::new().unwrap();
    let reminders = PeoplesReminders::new(Arc::new(store), Arc::new(policy));
    Desk {
        follows: ReminderFollows::new(Some(reminders.clone())),
        area: RemindersArea::new(Some(reminders), Arc::new(OnlyOneChat::default())),
        _folder: folder,
        ids: ConnectionIds::default(),
    }
}

impl Desk {
    fn dana(&self) -> Caller {
        let window = StandInConnection::with_room_for(1, &self.ids);
        owner_on(&window, person("dana", "acme"))
    }

    async fn set(&self, asked: Value) -> Result<Value, &'static str> {
        let answered = ask::<RemindersSet>(&*self.area, &self.dana(), asked).await;
        answered.map_err(|why| why.1)
    }

    async fn delete(&self, asked: Value) -> Result<Value, &'static str> {
        let answered = ask::<RemindersDelete>(&*self.area, &self.dana(), asked).await;
        answered.map_err(|why| why.1)
    }

    async fn list(&self) -> Value {
        let listed = ask::<RemindersList>(&*self.area, &self.dana(), json!({})).await;
        listed.unwrap()
    }
}

#[tokio::test]
async fn spec_reminders_007_a_chat_that_may_not_be_read_is_not_found() {
    let desk = desk();
    let set = |chat, until| json!({"requestId": until, "sessionId": chat, "untilMs": 5});
    let refused = desk.set(set(NOT_THEIRS, "1")).await;
    assert_eq!(refused, Err("reminder_session_not_found"));
    assert_eq!(desk.set(set("chat", "2")).await, Err("invalid_request"));
    assert_eq!(desk.set(set(CHAT, "")).await, Err("invalid_request"));
    assert_eq!(desk.set(set(CHAT, "3")).await, Ok(json!({"revision": 1})));
    let kept = json!({"revision": 1, "items": [{"sessionId": CHAT, "untilMs": 5}]});
    assert_eq!(desk.list().await, kept);
    let gone = desk.delete(json!({"requestId": "4", "sessionId": CHAT}));
    assert_eq!(gone.await, Ok(json!({"revision": 2})));
    let none = desk.delete(json!({"requestId": "5", "sessionId": NOT_THEIRS}));
    assert_eq!(none.await, Ok(json!({"revision": 2})));
    assert_eq!(desk.list().await, json!({"revision": 2, "items": []}));
}

#[tokio::test]
async fn spec_reminders_003_a_chat_deleted_while_it_is_set_aside_keeps_none() {
    let desk = desk();
    let asked = json!({"requestId": "1", "sessionId": DELETED_MEANWHILE});
    let refused = desk.set(asked).await;
    assert_eq!(refused, Err("reminder_session_not_found"));
    assert_eq!(desk.list().await, json!({"revision": 2, "items": []}));
}

#[test]
fn spec_reminders_006_only_its_own_follow_is_opened() {
    assert_eq!(ReminderFollows::new(None).methods(), [REMINDERS_FOLLOW]);
}

#[tokio::test]
async fn spec_reminders_007_only_the_person_themselves_is_answered() {
    let desk = desk();
    let dana = PrincipalId::new("dana").unwrap();
    let app = ExtensionAppId::new("notes").unwrap();
    let others = [
        AdmittedAs::Grant {
            receiver: "alex".into(),
            policy_revision: 1,
        },
        AdmittedAs::Share {
            person: "alex".into(),
        },
        AdmittedAs::Visitor {
            person: dana.clone(),
        },
        AdmittedAs::App {
            app: app.clone(),
            person: dana.clone(),
            project: None,
        },
    ];
    let asked = json!({"requestId": "r", "sessionId": CHAT});
    for other in others {
        let window = StandInConnection::with_room_for(1, &desk.ids);
        let caller = admitted_on(&window, person("dana", "acme"), other);
        let listed = ask::<RemindersList>(&*desk.area, &caller, json!({})).await;
        assert_eq!(listed.unwrap_err().1, "not_allowed");
        let set = ask::<RemindersSet>(&*desk.area, &caller, asked.clone()).await;
        assert_eq!(set.unwrap_err().1, "not_allowed");
        let gone = ask::<RemindersDelete>(&*desk.area, &caller, asked.clone()).await;
        assert_eq!(gone.unwrap_err().1, "not_allowed");
    }
    let follow = |app| FollowAsk {
        connection: desk.ids.next(),
        session: person("dana", "acme"),
        person: dana.clone(),
        app,
        method: REMINDERS_FOLLOW,
        params: json!({"followId": "f"}),
    };
    assert!(desk.follows.open(follow(None)).is_ok());
    let refused = desk.follows.open(follow(Some(app))).err();
    assert_eq!(refused, Some("not_allowed"));
    assert_eq!(desk.list().await["items"], json!([]));
}
