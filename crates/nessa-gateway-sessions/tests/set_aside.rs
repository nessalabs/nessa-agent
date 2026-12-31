use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth_ports::domain::MembershipRole;
use nessa_contract_sessions::methods::{
    SessionsArchive, SessionsCreate, SessionsDelete, SessionsSend, SessionsSteer,
};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::testing::{ask, owner, person, SignedIn};
use nessa_gateway_frame::Caller;
use nessa_gateway_sessions::stand_ins::{Chat, KeptSending, KeptUpkeep, StandInDoor, StandInTimes};
use nessa_gateway_sessions::{CameAt, SendingArea, SetAside, Standings, UpkeepArea};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

#[derive(Default)]
struct Heard(Mutex<Vec<String>>);

impl Heard {
    fn hear(&self, what: String) {
        self.0.lock().unwrap().push(what);
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[async_trait]
impl SetAside for Heard {
    async fn came(&self, _: &Caller) -> Option<CameAt> {
        self.hear("came".into());
        Some(CameAt(4))
    }

    async fn answered(&self, _: &Caller, chat: &ConversationId, request: &str, came: CameAt) {
        assert_eq!(chat.to_string(), CHAT);
        self.hear(format!("answered {request} {}", came.0));
    }

    async fn deleted(&self, _: &Caller, chat: &ConversationId, request: &str) {
        assert_eq!(chat.to_string(), CHAT);
        self.hear(format!("deleted {request}"));
    }
}

fn me() -> Caller {
    owner(person("person", "org"))
}

fn sending(heard: &Arc<Heard>) -> SendingArea {
    let signed_in = || Arc::new(SignedIn::now("person", "org", MembershipRole::Admin));
    let kept = Arc::new(KeptSending::default());
    SendingArea {
        door: Arc::new(StandInDoor::default()),
        standings: Standings {
            access: signed_in(),
            clock: signed_in(),
        },
        teams: None,
        times: Arc::new(StandInTimes::default()),
        chats: kept.clone(),
        turns: kept.clone(),
        notes: kept,
        set_aside: heard.clone(),
    }
}

fn message(request: &str) -> Value {
    json!({
        "sessionId": CHAT, "requestId": request, "turnId": request,
        "text": "hello", "attachments": [], "files": [],
    })
}

#[tokio::test]
async fn spec_reminders_003_an_accepted_message_is_heard_of_and_a_refused_one_is_not() {
    let heard = Arc::new(Heard::default());
    let area = sending(&heard);
    let refused = ask::<SessionsSend>(&area, &me(), message("no")).await;
    assert!(refused.is_err());
    assert_eq!(heard.take(), ["came"]);
    let chat = json!({ "sessionId": CHAT, "requestId": "made" });
    ask::<SessionsCreate>(&area, &me(), chat).await.unwrap();
    assert!(heard.take().is_empty());
    let sent = ask::<SessionsSend>(&area, &me(), message("one")).await;
    sent.unwrap();
    assert_eq!(heard.take(), ["came", "answered one 4"]);
    let steered = ask::<SessionsSteer>(&area, &me(), message("two")).await;
    steered.unwrap();
    assert_eq!(heard.take(), ["came", "answered two 4"]);
}

#[tokio::test]
async fn spec_reminders_003_only_a_deleted_chat_is_heard_of() {
    let heard = Arc::new(Heard::default());
    let upkeep = Arc::new(KeptUpkeep::default());
    let caller = me();
    let maker = ConversationCaller::signed_in(caller.session(), "create".into());
    upkeep.put(ConversationId::new(CHAT).unwrap(), Chat::of(&maker, true));
    let area = UpkeepArea {
        door: Arc::new(StandInDoor::default()),
        upkeep,
        set_aside: heard.clone(),
    };
    let asked = |request| json!({ "sessionId": CHAT, "requestId": request });
    let archived = ask::<SessionsArchive>(&area, &caller, asked("a")).await;
    archived.unwrap();
    assert!(heard.take().is_empty());
    let deleted = ask::<SessionsDelete>(&area, &caller, asked("d")).await;
    deleted.unwrap();
    assert_eq!(heard.take(), ["deleted d"]);
}
