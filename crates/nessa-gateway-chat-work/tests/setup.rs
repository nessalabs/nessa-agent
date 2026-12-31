use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    SessionsAnswerSetup, SessionsCloseSetup, SessionsGetSetup, SessionsRetrySetup,
};
use nessa_conversation::application::{
    ConversationCaller, SetupChange, SetupOutcome, WorkChange, WorkOutcome, WorkStanding,
};
use nessa_conversation::domain::{ChatSetup, SetupStands, SetupTrouble};
use nessa_gateway_chat_work::{ChatWork, ChatWorkArea, Failed, OpensChats};
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_gateway_frame::Caller;
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const UNSURE: Failed = Failed {
    code: Code::Unavailable,
    applied: Applied::Unknown,
};

struct Door;

#[async_trait]
impl OpensChats for Door {
    async fn open(
        &self,
        _: &'static str,
        caller: &Caller,
        _: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        Ok(ConversationCaller::signed_in(caller.session(), request_id))
    }
}

struct Kept {
    setup: Result<Option<ChatSetup>, Failed>,
    changed: Result<SetupOutcome, Failed>,
    asked: Mutex<Vec<String>>,
}

#[async_trait]
impl ChatWork for Kept {
    async fn standing(
        &self,
        _: ConversationId,
        _: ConversationCaller,
    ) -> Result<Option<WorkStanding>, Failed> {
        Ok(None)
    }

    async fn change(
        &self,
        _: ConversationId,
        _: ConversationCaller,
        _: WorkChange,
    ) -> Result<WorkOutcome, Failed> {
        Ok(WorkOutcome::NoWorktree)
    }

    async fn setup(
        &self,
        _: ConversationId,
        _: ConversationCaller,
    ) -> Result<Option<ChatSetup>, Failed> {
        self.setup.clone()
    }

    async fn change_setup(
        &self,
        _: ConversationId,
        by: ConversationCaller,
        step: SetupChange,
    ) -> Result<SetupOutcome, Failed> {
        let step = match step {
            SetupChange::Answer { commands, allows } => format!("{} {allows}", commands.join(";")),
            SetupChange::TryAgain => "again".into(),
            SetupChange::Close => "close".into(),
        };
        let by = by.principal_id.as_str().to_owned();
        self.asked.lock().unwrap().push(format!("{by}: {step}"));
        self.changed
    }
}

fn area(
    setup: Result<Option<ChatSetup>, Failed>,
    changed: Result<SetupOutcome, Failed>,
) -> (ChatWorkArea, Arc<Kept>) {
    let work = Arc::new(Kept {
        setup,
        changed,
        asked: Mutex::default(),
    });
    let area = ChatWorkArea {
        door: Arc::new(Door),
        work: work.clone(),
    };
    (area, work)
}

#[tokio::test]
async fn spec_wtsetup_007_each_state_is_told() {
    let ada = owner(person("ada", "org"));
    let failed = |trouble, said: &str| SetupStands::Failed {
        at: 1,
        trouble,
        said: said.into(),
    };
    let known = |stands, mut wire: Value| {
        wire["commands"] = json!(["one", "two"]);
        let commands = vec!["one".into(), "two".into()];
        (
            Some(ChatSetup {
                commands,
                folder: None,
                is_closed: false,
                stands,
            }),
            json!({ "setup": wire }),
        )
    };
    let mut cases = vec![
        (None, json!({})),
        known(SetupStands::Asks, json!({ "state": "asks" })),
        known(
            SetupStands::Running { at: 1 },
            json!({ "state": "running", "step": 1 }),
        ),
        known(SetupStands::Done, json!({ "state": "done" })),
        known(
            failed(SetupTrouble::Unknown, ""),
            json!({ "state": "failed", "step": 1, "cause": "unknown" }),
        ),
    ];
    for (trouble, cause) in [
        (SetupTrouble::ToolMissing, "tool_missing"),
        (SetupTrouble::LockFileOld, "lock_file_old"),
        (SetupTrouble::NoNetwork, "no_network"),
        (SetupTrouble::DiskFull, "disk_full"),
        (SetupTrouble::TookTooLong, "took_too_long"),
        (SetupTrouble::NessaStopped, "nessa_stopped"),
    ] {
        let wire = json!({ "state": "failed", "step": 1, "cause": cause, "said": "no" });
        cases.push(known(failed(trouble, "no"), wire));
    }
    for (setup, wire) in cases {
        let (area, _) = area(Ok(setup), Ok(SetupOutcome::Done));
        let read = ask::<SessionsGetSetup>(&area, &ada, json!({ "sessionId": CHAT })).await;
        assert_eq!(read, Ok(wire));
    }
    let (area, _) = area(Err(UNSURE), Ok(SetupOutcome::Done));
    let read = ask::<SessionsGetSetup>(&area, &ada, json!({ "sessionId": CHAT })).await;
    assert_eq!(read.unwrap_err().1, "unavailable");
}

#[tokio::test]
async fn spec_wtsetup_007_an_answer_and_another_try() {
    let ada = owner(person("ada", "org"));
    let answer =
        json!({ "sessionId": CHAT, "requestId": "r", "commands": ["one", "two"], "allows": false });
    let again = json!({ "sessionId": CHAT, "requestId": "r" });
    for (changed, wire) in [
        (SetupOutcome::Done, "done"),
        (SetupOutcome::NothingToAsk, "nothing_to_ask"),
        (SetupOutcome::OtherCommands, "other_commands"),
        (SetupOutcome::NotFailed, "not_failed"),
        (SetupOutcome::TurnedOff, "turned_off"),
    ] {
        let (area, work) = area(Ok(None), Ok(changed));
        let told = Ok(json!({ "requestId": "r", "outcome": wire }));
        assert_eq!(
            ask::<SessionsAnswerSetup>(&area, &ada, answer.clone()).await,
            told
        );
        assert_eq!(
            ask::<SessionsRetrySetup>(&area, &ada, again.clone()).await,
            told
        );
        assert_eq!(
            ask::<SessionsCloseSetup>(&area, &ada, again.clone()).await,
            told
        );
        let asked = work.asked.lock().unwrap().clone();
        assert_eq!(asked, ["ada: one;two false", "ada: again", "ada: close"]);
    }
    let (area, _) = area(Ok(None), Err(UNSURE));
    let unsure = ask::<SessionsRetrySetup>(&area, &ada, again).await;
    let unsure = unsure.unwrap_err();
    assert_eq!((unsure.0, unsure.1), (Happened::Unknown, "unavailable"));
}
