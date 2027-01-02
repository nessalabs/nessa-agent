use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_sessions::methods::{SessionsAddWork, SessionsGetWork, SessionsUndoWork};
use nessa_conversation::application::{
    ConversationCaller, SetupChange, SetupOutcome, WorkChange, WorkOutcome, WorkStanding,
};
use nessa_conversation::domain::ChatSetup;
use nessa_gateway_chat_work::{ChatWork, ChatWorkArea, Failed, OpensChats, ServiceChatWork};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::{Applied, ErrorCode, Method};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const METHODS: [&str; 3] = ["sessions.getWork", "sessions.addWork", "sessions.undoWork"];

#[derive(Default)]
struct Door(Option<&'static str>);

#[async_trait]
impl OpensChats for Door {
    async fn open(
        &self,
        _: &'static str,
        caller: &Caller,
        _: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        let by = ConversationCaller::signed_in(caller.session(), request_id);
        self.0.map_or(Ok(by), Err)
    }
}

struct Kept {
    stands: Result<Option<WorkStanding>, Failed>,
    outcome: Result<WorkOutcome, Failed>,
    asked: Mutex<Vec<(String, WorkChange)>>,
}

impl Kept {
    fn with(outcome: Result<WorkOutcome, Failed>) -> Self {
        Self {
            stands: outcome.clone().map(|_| None),
            outcome,
            asked: Mutex::default(),
        }
    }
}

#[async_trait]
impl ChatWork for Kept {
    async fn standing(
        &self,
        _: ConversationId,
        _: ConversationCaller,
    ) -> Result<Option<WorkStanding>, Failed> {
        self.stands.clone()
    }

    async fn change(
        &self,
        _: ConversationId,
        by: ConversationCaller,
        change: WorkChange,
    ) -> Result<WorkOutcome, Failed> {
        let by = by.principal_id.as_str().to_owned();
        self.asked.lock().unwrap().push((by, change));
        self.outcome.clone()
    }

    async fn setup(
        &self,
        _: ConversationId,
        _: ConversationCaller,
    ) -> Result<Option<ChatSetup>, Failed> {
        Ok(None)
    }

    async fn change_setup(
        &self,
        _: ConversationId,
        _: ConversationCaller,
        _: SetupChange,
    ) -> Result<SetupOutcome, Failed> {
        Ok(SetupOutcome::NothingToAsk)
    }
}

fn area(door: Door, work: Arc<dyn ChatWork>) -> ChatWorkArea {
    ChatWorkArea {
        door: Arc::new(door),
        work,
    }
}

fn told<E: ErrorCode>(refused: Refused<E>) -> (String, Applied) {
    let (applied, reason): (_, &dyn ErrorCode) = match &refused {
        Refused::Because(own) => (Applied::No, own),
        Refused::Unknown(own) => (Applied::Unknown, own),
        Refused::Shared(shared) => (Applied::No, shared),
        Refused::UnknownShared(shared) => (Applied::Unknown, shared),
    };
    (reason.code().to_owned(), applied)
}

async fn on<M: Method>(area: &ChatWorkArea, params: Value) -> Result<Value, (String, Applied)>
where
    ChatWorkArea: Handle<M>,
{
    let params = serde_json::from_value(params).unwrap();
    let answer = Handle::<M>::handle(area, &owner(person("person", "org")), params).await;
    Ok(serde_json::to_value(answer.map_err(told)?).unwrap())
}

async fn call(area: &ChatWorkArea, method: &str) -> Result<Value, (String, Applied)> {
    let change = json!({ "sessionId": CHAT, "requestId": "request" });
    match method {
        "sessions.getWork" => on::<SessionsGetWork>(area, json!({ "sessionId": CHAT })).await,
        "sessions.addWork" => on::<SessionsAddWork>(area, change).await,
        _ => on::<SessionsUndoWork>(area, change).await,
    }
}

#[tokio::test]
async fn spec_chatwork_009_each_outcome_is_told() {
    let many: Vec<String> = (0..150).map(|each| format!("{each}.txt")).collect();
    for (outcome, wire, files) in [
        (WorkOutcome::Done, "done", 0),
        (WorkOutcome::NothingNew, "nothing_new", 0),
        (WorkOutcome::NothingToUndo, "nothing_to_undo", 0),
        (WorkOutcome::NoWorktree, "no_worktree", 0),
        (WorkOutcome::OtherRepository, "other_repository", 0),
        (WorkOutcome::WorktreeUnfinished, "worktree_unfinished", 0),
        (WorkOutcome::WorktreeUnreadable, "worktree_unreadable", 0),
        (
            WorkOutcome::WorktreeOnOtherBranch,
            "worktree_on_other_branch",
            0,
        ),
        (WorkOutcome::Conflict(vec!["a".into()]), "conflict", 1),
        (WorkOutcome::Combining(vec!["a".into()]), "combining", 1),
        (WorkOutcome::OpenEdits(many), "open_edits", 100),
        (WorkOutcome::BranchGone, "branch_gone", 0),
        (WorkOutcome::BranchInUse, "branch_in_use", 0),
        (WorkOutcome::BranchMoving, "branch_moving", 0),
        (WorkOutcome::BeingSetUp, "being_set_up", 0),
        (WorkOutcome::ProjectUnfinished, "project_unfinished", 0),
    ] {
        let kept = Arc::new(Kept::with(Ok(outcome)));
        let area = area(Door::default(), kept.clone());
        for method in ["sessions.addWork", "sessions.undoWork"] {
            let answer = call(&area, method).await.unwrap();
            assert_eq!(answer["requestId"], "request");
            assert_eq!(answer["outcome"], wire);
            assert_eq!(answer["files"].as_array().unwrap().len(), files, "{wire}");
            assert_eq!(answer["truncated"], files == 100, "{wire}");
        }
        let asked = |change| ("person".to_owned(), change);
        assert_eq!(
            *kept.asked.lock().unwrap(),
            [asked(WorkChange::Add), asked(WorkChange::Undo)]
        );
    }
}

#[tokio::test]
async fn spec_chatwork_009_where_the_work_stands_is_told() {
    let mut kept = Kept::with(Ok(WorkOutcome::Done));
    let none = area(Door::default(), Arc::new(Kept::with(Ok(WorkOutcome::Done))));
    assert_eq!(call(&none, "sessions.getWork").await, Ok(json!({})));
    kept.stands = Ok(Some(WorkStanding {
        into: "main".into(),
        can_add: true,
        can_undo: false,
        combining: false,
        unsolved: Vec::new(),
    }));
    let some = area(Door::default(), Arc::new(kept));
    let work = json!({
        "into": "main",
        "canAdd": true,
        "canUndo": false,
        "combining": false,
        "unsolved": [],
    });
    assert_eq!(
        call(&some, "sessions.getWork").await,
        Ok(json!({ "work": work }))
    );
}

#[tokio::test]
async fn spec_combine_006_names_what_is_open() {
    for (combining, open, named) in [(true, 0, 0), (false, 2, 2), (false, 150, 100)] {
        let mut kept = Kept::with(Ok(WorkOutcome::Done));
        kept.stands = Ok(Some(WorkStanding {
            into: "main".into(),
            can_add: true,
            can_undo: false,
            combining,
            unsolved: (0..open).map(|each| format!("{each}.txt")).collect(),
        }));
        let area = area(Door::default(), Arc::new(kept));
        let told = call(&area, "sessions.getWork").await.unwrap();
        assert_eq!(told["work"]["combining"], combining);
        let files = told["work"]["unsolved"].as_array().unwrap();
        assert_eq!(files.len(), named);
    }
}

#[tokio::test]
async fn spec_chatwork_009_a_refusal_says_whether_it_may_have_happened() {
    for (code, wire) in [
        (Code::SessionDeleted, "session_deleted"),
        (Code::Unavailable, "unavailable"),
    ] {
        for applied in [Applied::No, Applied::Unknown] {
            let kept = Kept::with(Err(Failed { code, applied }));
            let area = area(Door::default(), Arc::new(kept));
            for method in METHODS {
                assert_eq!(call(&area, method).await, Err((wire.to_owned(), applied)));
            }
        }
    }
    let failed = Failed {
        code: Code::TurnRunning,
        applied: Applied::No,
    };
    let running = area(Door::default(), Arc::new(Kept::with(Err(failed))));
    let refused = Err(("turn_running".to_owned(), Applied::No));
    assert_eq!(call(&running, "sessions.addWork").await, refused);
    assert_eq!(call(&running, "sessions.undoWork").await, refused);
}

#[tokio::test]
async fn spec_chatwork_009_a_shut_door_changes_nothing() {
    for method in METHODS {
        let kept = Arc::new(Kept::with(Ok(WorkOutcome::Done)));
        for (code, wire) in [
            ("not_allowed", "not_allowed"),
            ("session_not_found", "session_not_found"),
            ("not_a_code", "unavailable"),
        ] {
            let shut = area(Door(Some(code)), kept.clone());
            let refused = Err((wire.to_owned(), Applied::No));
            assert_eq!(call(&shut, method).await, refused);
        }
        assert!(kept.asked.lock().unwrap().is_empty());
        let none = area(Door::default(), Arc::new(ServiceChatWork(None)));
        let refused = Err(("not_supported".to_owned(), Applied::No));
        assert_eq!(call(&none, method).await, refused);
    }
}
