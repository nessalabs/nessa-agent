use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteState};
use nessa_conversation::application::{
    ConversationCaller, RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationTitle};

use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;
use crate::sending::{Fork, NewChats, Notes, SentTurn, Turns};

#[async_trait]
pub trait SendingHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn new_id(&self) -> ConversationId;

    fn chats(&self) -> &dyn NewChats;

    fn turns(&self) -> &dyn Turns;

    fn notes(&self) -> &dyn Notes;

    async fn settled(&self, owner: &ConversationCaller, chat: &ConversationId);
}

struct Asking<'a> {
    harness: &'a dyn SendingHarness,
    principal: &'a str,
    chat: ConversationId,
}

impl<'a> Asking<'a> {
    async fn new(harness: &'a dyn SendingHarness, principal: &'a str) -> Asking<'a> {
        let asking = Asking {
            harness,
            principal,
            chat: harness.new_id(),
        };
        let made = harness
            .chats()
            .create(asking.opened("make"), wanted())
            .await;
        assert_eq!(made, Ok(()));
        asking
    }

    fn opened(&self, request_id: &str) -> Opened {
        Opened {
            chat: self.chat.clone(),
            acting: self.harness.person(self.principal, request_id),
        }
    }

    fn by(&self, request_id: &str) -> Commanded {
        Commanded {
            chat: self.opened(request_id),
            by: self.harness.person(self.principal, request_id),
            started: Initiation::owner(),
        }
    }

    async fn send(&self, request_id: &str, turn: &str, text: &str) -> Result<String, NotRun> {
        let sent = self
            .harness
            .turns()
            .submit(self.by(request_id), sent(turn, text));
        let sent = sent.await.map(|receipt| receipt.execution_id);
        let owner = self.harness.person(self.principal, "look");
        self.harness.settled(&owner, &self.chat).await;
        sent
    }
}

fn wanted() -> RequestedConversation {
    RequestedConversation::default()
}

fn said(text: &str) -> SubmittedMessage {
    SubmittedMessage {
        text: text.to_owned(),
        ..SubmittedMessage::default()
    }
}

fn sent(turn: &str, text: &str) -> SentTurn {
    SentTurn {
        id: turn.to_owned(),
        message: said(text),
        mode: SubmissionMode::Queue,
        offers_remember: false,
        queued: None,
    }
}

fn refused<T>(code: Code) -> Result<T, NotRun> {
    Err(NotRun {
        code,
        applied: Applied::No,
        beside: None,
    })
}

fn conflict<T>() -> Result<T, NotRun> {
    Err(NotRun {
        code: Code::SubmissionConflict,
        applied: Applied::Unknown,
        beside: None,
    })
}

pub async fn sending_contract(harness: &dyn SendingHarness) {
    a_chat_is_made_once(harness).await;
    a_chat_is_copied_by_who_owns_it(harness).await;
    a_turn_is_taken_once(harness).await;
    a_stop_is_taken_once(harness).await;
    a_note_is_left_once(harness).await;
    nobody_sends_into_a_chat_that_is_not_theirs(harness).await;
}

async fn a_chat_is_made_once(harness: &dyn SendingHarness) {
    let asking = Asking::new(harness, "makes").await;
    let chats = harness.chats();
    let full = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Full),
        ..wanted()
    };

    assert_eq!(chats.create(asking.opened("make"), wanted()).await, Ok(()));
    assert_eq!(
        chats.created(asking.opened("make"), wanted()).await,
        Ok(Some(CreationStage::Ready))
    );
    assert_eq!(
        chats.created(asking.opened("never"), wanted()).await,
        Ok(None)
    );
    assert_eq!(
        chats.create(asking.opened("make"), full()).await,
        conflict()
    );
    assert_eq!(
        chats.created(asking.opened("make"), full()).await,
        refused(Code::SubmissionConflict)
    );
}

async fn a_chat_is_copied_by_who_owns_it(harness: &dyn SendingHarness) {
    let source = Asking::new(harness, "copies").await;
    assert_eq!(
        source.send("send", "turn", "hello").await,
        Ok("turn".to_owned())
    );
    let of = |source: &ConversationId| Fork {
        source: source.clone(),
        title: Some(ConversationTitle::new("A copy").expect("a title")),
        side: false,
    };
    let into = |principal: &str| Opened {
        chat: harness.new_id(),
        acting: harness.person(principal, "copy"),
    };

    let copy = into("copies");
    assert_eq!(
        harness.chats().fork(copy.clone(), of(&source.chat)).await,
        Ok(())
    );
    assert_eq!(harness.chats().fork(copy, of(&source.chat)).await, Ok(()));
    assert_eq!(
        harness
            .chats()
            .fork(into("another"), of(&source.chat))
            .await,
        refused(Code::ConversationNotFound)
    );
    assert_eq!(
        harness
            .chats()
            .fork(into("copies"), of(&harness.new_id()))
            .await,
        refused(Code::ConversationNotFound)
    );
}

async fn a_turn_is_taken_once(harness: &dyn SendingHarness) {
    let asking = Asking::new(harness, "sends").await;
    let turns = harness.turns();
    let look = |request, turn: &str, text| {
        turns.submitted(
            asking.by(request),
            turn.to_owned(),
            said(text),
            SubmissionMode::Queue,
        )
    };

    assert_eq!(
        asking.send("send", "turn", "hello").await,
        Ok("turn".to_owned())
    );
    assert_eq!(
        asking.send("send", "turn", "hello").await,
        Ok("turn".to_owned())
    );
    assert_eq!(asking.send("send", "turn", "goodbye").await, conflict());
    let found = look("send", "turn", "hello")
        .await
        .expect("a look")
        .expect("the turn");
    assert_eq!(
        (found.stage, found.outcome),
        (MutationStage::Settled, Some(MutationOutcome::Dispatched))
    );
    assert_eq!(look("never", "turn", "hello").await, Ok(None));
    assert_eq!(
        look("send", "turn", "goodbye").await,
        refused(Code::SubmissionConflict)
    );
}

async fn a_stop_is_taken_once(harness: &dyn SendingHarness) {
    let asking = Asking::new(harness, "stops").await;
    let turns = harness.turns();
    let stop = |turn: &str| turns.stop(asking.by("stop"), turn.to_owned());
    let look = |request, turn: &str| turns.stopped(asking.by(request), turn.to_owned());

    assert_eq!(
        asking.send("send", "turn", "hello").await,
        Ok("turn".to_owned())
    );
    let stopped = stop("turn").await.expect("a stop");
    assert_eq!(
        (stopped.stage, stopped.outcome),
        (MutationStage::Settled, Some(MutationOutcome::AlreadyFinal))
    );
    assert_eq!(stop("turn").await, Ok(stopped));
    assert_eq!(stop("other").await, conflict());
    assert_eq!(look("stop", "turn").await, Ok(Some(stopped)));
    assert_eq!(look("never", "turn").await, Ok(None));
}

async fn a_note_is_left_once(harness: &dyn SendingHarness) {
    let asking = Asking::new(harness, "notes").await;
    let notes = harness.notes();
    let leave = |text: &str, delivery| notes.leave(asking.by("note"), text.to_owned(), delivery);

    let left = leave("look", NoteDelivery::RecordOnly)
        .await
        .expect("a note");
    assert_eq!(left.state, NoteState::Recorded);
    assert_eq!(
        leave("look", NoteDelivery::RecordOnly).await,
        Ok(left.clone())
    );
    assert_eq!(
        leave("away", NoteDelivery::RecordOnly).await,
        refused(Code::IdempotencyConflict)
    );
    assert_eq!(notes.left(asking.by("note")).await, Ok(Some(left)));
    assert_eq!(notes.left(asking.by("never")).await, Ok(None));
}

async fn nobody_sends_into_a_chat_that_is_not_theirs(harness: &dyn SendingHarness) {
    let asking = Asking::new(harness, "own").await;
    let nowhere = harness.new_id();

    for (chat, principal) in [(asking.chat.clone(), "other"), (nowhere, "own")] {
        let by = |request: &str| Commanded {
            chat: Opened {
                chat: chat.clone(),
                acting: harness.person(principal, request),
            },
            by: harness.person(principal, request),
            started: Initiation::owner(),
        };
        let (turns, notes) = (harness.turns(), harness.notes());
        let turn = || "turn".to_owned();
        let note = notes.leave(by("note"), "look".to_owned(), NoteDelivery::RecordOnly);
        assert_eq!(
            [
                turns.submit(by("send"), sent("turn", "hello")).await.err(),
                turns.stop(by("stop"), turn()).await.err(),
                turns.stopped(by("stop"), turn()).await.err(),
                note.await.err(),
                notes.left(by("note")).await.err(),
            ]
            .map(|refused| refused.map(|refused| refused.code)),
            [const { Some(Code::ConversationNotFound) }; 5],
            "{principal}"
        );
    }
}
