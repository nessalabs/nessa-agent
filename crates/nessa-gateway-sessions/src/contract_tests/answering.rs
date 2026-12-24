use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_conversation::application::ConversationCaller;
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

use crate::answering::{Asked, Questions, Range, Reviews};
use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;

#[async_trait]
pub trait AnsweringHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn reviews(&self) -> &dyn Reviews;

    fn questions(&self) -> &dyn Questions;

    async fn review(&self, owner: &ConversationCaller) -> (ConversationId, Asked);

    async fn question(&self, owner: &ConversationCaller) -> (ConversationId, Asked);
}

pub async fn answering_contract(harness: &dyn AnsweringHarness) {
    a_review_is_shown_in_parts(harness).await;
    a_review_is_answered_once(harness).await;
    a_review_is_cancelled_once(harness).await;
    a_question_is_answered_once(harness).await;
}

struct Waiting<'a> {
    harness: &'a dyn AnsweringHarness,
    chat: ConversationId,
    asked: Asked,
}

impl Waiting<'_> {
    fn opened(&self, principal: &str) -> Opened {
        Opened {
            chat: self.chat.clone(),
            acting: self.harness.person(principal, "answer"),
        }
    }

    fn by(&self, principal: &str) -> Commanded {
        let chat = self.opened(principal);
        Commanded {
            by: chat.acting.clone(),
            chat,
            started: Initiation::owner(),
        }
    }

    async fn answer(&self, principal: &str) -> Option<NotRun> {
        let (by, asked) = (self.by(principal), self.asked.clone());
        let allow = "allow".to_owned();
        let answered = self
            .harness
            .reviews()
            .answer(by, asked, allow, PermissionCaller::Grant);
        answered.await.err()
    }
}

fn refused(code: Code) -> Option<NotRun> {
    Some(NotRun {
        code,
        applied: Applied::No,
        beside: None,
    })
}

fn codes(refused: Option<NotRun>) -> Option<(Code, Applied)> {
    refused.map(|refused| (refused.code, refused.applied))
}

async fn a_review_is_shown_in_parts(harness: &dyn AnsweringHarness) {
    let (chat, asked) = harness.review(&harness.person("shows", "ask")).await;
    let waiting = Waiting {
        harness,
        chat,
        asked,
    };
    let reviews = harness.reviews();
    let show = |principal, key: &str, offset, most| {
        reviews.show(
            waiting.opened(principal),
            key.to_owned(),
            Range { offset, most },
        )
    };
    let key = waiting.asked.key.as_str();

    let whole = show("shows", key, 0, 32_768).await.expect("a review");
    assert_eq!(whole.total, whole.bytes.len() as u64);
    assert!(whole.total > 4);
    let tail = show("shows", key, 3, 1).await.expect("a part");
    assert_eq!(
        (tail.bytes.as_slice(), tail.total),
        (&whole.bytes[3..4], whole.total)
    );
    for past in [whole.total, whole.total + 1] {
        assert_eq!(
            show("shows", key, past, 1).await.err(),
            refused(Code::InvalidRequest)
        );
    }
    assert!(show("another", key, 0, 1).await.is_err());
    assert_eq!(
        show("shows", &"0".repeat(32), 0, 1).await.err(),
        refused(Code::StalePermission)
    );
}

async fn a_review_is_answered_once(harness: &dyn AnsweringHarness) {
    let (chat, asked) = harness.review(&harness.person("answers", "ask")).await;
    let waiting = Waiting {
        harness,
        chat,
        asked,
    };

    assert_eq!(
        codes(waiting.answer("another").await),
        Some((Code::ConversationNotFound, Applied::No))
    );
    assert_eq!(waiting.answer("answers").await, None);
    assert_eq!(
        codes(waiting.answer("answers").await).map(|(code, _)| code),
        Some(Code::StalePermission)
    );
}

async fn a_review_is_cancelled_once(harness: &dyn AnsweringHarness) {
    let (chat, asked) = harness.review(&harness.person("cancels", "ask")).await;
    let waiting = Waiting {
        harness,
        chat,
        asked,
    };
    let cancel = || {
        let (by, asked) = (waiting.by("cancels"), waiting.asked.clone());
        harness.reviews().cancel(by, asked, "not now".to_owned())
    };

    assert_eq!(cancel().await, Ok(()));
    assert_eq!(
        codes(cancel().await.err()).map(|(code, _)| code),
        Some(Code::StalePermission)
    );
}

async fn a_question_is_answered_once(harness: &dyn AnsweringHarness) {
    let (chat, asked) = harness.question(&harness.person("says", "ask")).await;
    let waiting = Waiting {
        harness,
        chat,
        asked,
    };
    let say = || {
        let (by, asked) = (waiting.by("says"), waiting.asked.clone());
        harness.questions().answer(by, asked, None)
    };
    let whole = Range {
        offset: 0,
        most: 32_768,
    };
    let key = waiting.asked.key.clone();
    let shown = harness.questions().show(waiting.opened("says"), key, whole);
    let shown = shown.await.expect("a question");

    assert_eq!(shown.total, shown.bytes.len() as u64);
    assert_eq!(say().await, Ok(()));
    assert_eq!(
        codes(say().await.err()).map(|(code, _)| code),
        Some(Code::StalePermission)
    );
}
