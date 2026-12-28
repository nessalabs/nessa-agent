use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_gateway_desk::{MayNotSee, ReferencesArea, SeesChats};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, Caller, Happened, LaneSizes, Lanes, NotAdmitted, WayIn};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

const ITS_CHAT: &str = "0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11";
const NOT_ITS_CHAT: &str = "1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22";

struct Chats {
    up: bool,
}

#[async_trait]
impl SeesChats for Chats {
    async fn may_see(&self, _: &Caller, chat: &ConversationId) -> Result<(), MayNotSee> {
        match (self.up, chat.to_string().as_str()) {
            (false, _) => Err(MayNotSee::Unavailable),
            (true, ITS_CHAT) => Ok(()),
            (true, _) => Err(MayNotSee::NoSuchChat),
        }
    }
}

fn an_app() -> StandInGate {
    let mut gate = StandInGate::default();
    gate.admits = Some(AdmittedAs::App {
        app: ExtensionAppId::new("notes".to_owned()).unwrap(),
        person: PrincipalId::new("ada").unwrap(),
        project: None,
    });
    gate
}

async fn ask(up: bool, gate: &StandInGate, params: Value) -> Told {
    let area = ReferencesArea::new(Arc::new(Chats { up }));
    let way_in = WayIn::new(area.routes(), StandInWire::default());
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let request = way_in
        .request(
            "window.show",
            "frame".into(),
            params,
            connected(person("notes", "acme")),
            Arc::new(KeptEnds::default()),
        )
        .expect("the area answers the method");
    let Ok(admitted) = way_in.admit(&lanes, request) else {
        panic!("a place is free");
    };
    way_in.answer(admitted, gate).await
}

fn chat(id: &str) -> Value {
    json!({ "kind": "session", "sessionId": id })
}

#[tokio::test]
async fn spec_appref_001_an_app_has_a_chat_it_may_read_opened() {
    let Told::Answer(answer) = ask(true, &an_app(), chat(ITS_CHAT)).await else {
        panic!("its own chat was refused");
    };
    assert_eq!(answer, chat(ITS_CHAT));
}

#[tokio::test]
async fn spec_appref_001_each_refusal_opens_nothing_and_says_so() {
    let mut refusing = StandInGate::default();
    refusing.refuses = Some(NotAdmitted {
        code: "not_allowed",
    });
    for (up, gate, params, code) in [
        (true, an_app(), chat(NOT_ITS_CHAT), "not_found"),
        (false, an_app(), chat(ITS_CHAT), "unavailable"),
        (true, an_app(), chat("x"), "invalid_request"),
        (
            true,
            an_app(),
            json!({ "kind": "file", "sessionId": ITS_CHAT }),
            "invalid_request",
        ),
        (true, StandInGate::default(), chat(ITS_CHAT), "not_allowed"),
        (true, refusing, chat(ITS_CHAT), "not_allowed"),
    ] {
        let Told::Refusal(refusal) = ask(up, &gate, params.clone()).await else {
            panic!("{params} was answered");
        };
        assert_eq!((refusal.code, refusal.happened), (code, Happened::No));
    }
}
