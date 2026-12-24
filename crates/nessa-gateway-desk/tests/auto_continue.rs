use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_gateway_desk::{AutoContinue, AutoContinueArea, NotSet};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{Caller, Happened, LaneSizes, Lanes, NotAdmitted, WayIn};
use serde_json::{json, Value};

struct Remembers {
    asked: Mutex<Vec<(String, String, bool)>>,
    answers: Result<bool, NotSet>,
}

#[async_trait]
impl AutoContinue for Remembers {
    async fn set(&self, caller: &Caller, request_id: &str, on: bool) -> Result<bool, NotSet> {
        self.asked.lock().unwrap().push((
            caller.principal().as_str().to_owned(),
            request_id.to_owned(),
            on,
        ));
        self.answers
    }
}

type Asked = Vec<(String, String, bool)>;

async fn ask(answers: Result<bool, NotSet>, gate: &StandInGate, params: Value) -> (Told, Asked) {
    let port = Arc::new(Remembers {
        asked: Mutex::default(),
        answers,
    });
    let area = AutoContinueArea::new(port.clone());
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
            "conversation.setUsageLimitAutoContinue",
            "frame".into(),
            params,
            connected(person("ada", "acme")),
            Arc::new(KeptEnds::default()),
        )
        .expect("the area answers the method");
    let Ok(admitted) = way_in.admit(&lanes, request) else {
        panic!("a place is free");
    };
    let told = way_in.answer(admitted, gate).await;
    let asked = port.asked.lock().unwrap().clone();
    (told, asked)
}

fn switch(on: bool) -> Value {
    json!({ "requestId": "r-1", "enabled": on })
}

#[tokio::test]
async fn the_answer_is_what_the_gateway_kept() {
    for (asks_for, kept) in [(true, true), (false, false), (true, false)] {
        let (told, asked) = ask(Ok(kept), &StandInGate::default(), switch(asks_for)).await;
        let Told::Answer(answer) = told else {
            panic!("the switch was refused");
        };
        assert_eq!(
            serde_json::to_value(answer).unwrap(),
            json!({ "requestId": "r-1", "enabled": kept })
        );
        assert_eq!(asked, [("ada".into(), "r-1".into(), asks_for)]);
    }
}

#[tokio::test]
async fn each_refusal_says_whether_the_switch_may_have_changed() {
    for (why, code, happened) in [
        (NotSet::NoChatsHere, "unknown_method", Happened::No),
        (NotSet::NotAllowed, "forbidden", Happened::No),
        (NotSet::Unreadable, "invalid_request", Happened::No),
        (NotSet::RequestReused, "request_reused", Happened::No),
        (
            NotSet::NobodyAnswered,
            "temporarily_unavailable",
            Happened::No,
        ),
        (NotSet::Unsure, "temporarily_unavailable", Happened::Unknown),
    ] {
        let (told, _) = ask(Err(why), &StandInGate::default(), switch(true)).await;
        let Told::Refusal(refusal) = told else {
            panic!("{why:?} was answered");
        };
        assert_eq!(
            (refusal.code, refusal.happened),
            (code, happened),
            "{why:?}"
        );
    }
}

#[tokio::test]
async fn a_caller_cedar_refuses_or_who_leaves_a_param_out_asks_nobody() {
    let mut refusing = StandInGate::default();
    refusing.refuses = Some(NotAdmitted { code: "forbidden" });
    for (gate, params, code) in [
        (&refusing, switch(true), "forbidden"),
        (
            &StandInGate::default(),
            json!({ "requestId": "r-1" }),
            "invalid_request",
        ),
    ] {
        let (told, asked) = ask(Ok(true), gate, params).await;
        let Told::Refusal(refusal) = told else {
            panic!("{code} was let in");
        };
        assert_eq!((refusal.code, refusal.happened), (code, Happened::No));
        assert!(asked.is_empty());
    }
}
