use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation::application::ConversationCaller;
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_session_view::domain::{ConversationId, ConversationTitle};

use crate::door::Opened;
use crate::failed::Failed;
use crate::upkeep::ChatUpkeep;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub title: Option<String>,
    pub archived: bool,
}

#[async_trait]
pub trait UpkeepHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn upkeep(&self) -> &dyn ChatUpkeep;

    fn put(&self, owner: &ConversationCaller, said: bool) -> ConversationId;

    async fn listed(&self, owner: &ConversationCaller, chat: &ConversationId) -> Option<Listed>;
}

fn title(value: &str) -> ConversationTitle {
    ConversationTitle::new(value).expect("a title")
}

fn nothing(code: ConversationErrorCode) -> Result<bool, Failed> {
    Err(Failed {
        code,
        applied: Applied::No,
    })
}

fn opened(chat: &ConversationId, acting: &ConversationCaller) -> Opened {
    Opened {
        chat: chat.clone(),
        acting: acting.clone(),
    }
}

pub async fn upkeep_contract(harness: &dyn UpkeepHarness) {
    a_changed_name_is_read_back_and_a_repeat_changes_nothing(harness).await;
    a_chat_put_away_comes_back_with_its_name(harness).await;
    a_chat_nothing_was_said_in_stays_unlisted(harness).await;
    a_delete_is_final_and_its_first_request_is_known_again(harness).await;
    nobody_changes_a_chat_that_is_not_theirs(harness).await;
    a_request_without_an_id_changes_nothing(harness).await;
}

async fn a_changed_name_is_read_back_and_a_repeat_changes_nothing(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "rename");
    let chat = harness.put(&owner, true);
    let upkeep = harness.upkeep();
    let name = |name: &str| upkeep.rename(opened(&chat, &owner), title(name));

    assert_eq!(name("First").await, Ok(true));
    assert_eq!(name("First").await, Ok(false));
    assert_eq!(name("Second").await, Ok(true));

    let listed = harness.listed(&owner, &chat).await.expect("it is listed");
    assert_eq!(listed.title.as_deref(), Some("Second"));
    assert!(!listed.archived);
}

async fn a_chat_put_away_comes_back_with_its_name(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "archive");
    let chat = harness.put(&owner, true);
    let upkeep = harness.upkeep();
    let put_away = |archived| upkeep.archive(opened(&chat, &owner), archived);

    assert_eq!(put_away(false).await, Ok(false));
    assert_eq!(put_away(true).await, Ok(true));
    assert_eq!(put_away(true).await, Ok(false));
    assert_eq!(
        upkeep.rename(opened(&chat, &owner), title("Kept")).await,
        Ok(true)
    );
    let kept = |archived| {
        Some(Listed {
            title: Some("Kept".to_owned()),
            archived,
        })
    };
    assert_eq!(harness.listed(&owner, &chat).await, kept(true));
    assert_eq!(put_away(false).await, Ok(true));
    assert_eq!(harness.listed(&owner, &chat).await, kept(false));
}

async fn a_chat_nothing_was_said_in_stays_unlisted(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "unsaid");
    let chat = harness.put(&owner, false);
    let upkeep = harness.upkeep();

    assert_eq!(
        upkeep.rename(opened(&chat, &owner), title("Empty")).await,
        Ok(false)
    );
    assert_eq!(upkeep.archive(opened(&chat, &owner), true).await, Ok(false));
    assert_eq!(harness.listed(&owner, &chat).await, None);
}

async fn a_delete_is_final_and_its_first_request_is_known_again(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "delete");
    let later = harness.person("person", "delete-later");
    let chat = harness.put(&owner, true);
    let upkeep = harness.upkeep();
    let delete = |by: &ConversationCaller, artifacts| upkeep.delete(opened(&chat, by), artifacts);

    assert_eq!(delete(&owner, ChatArtifacts::Keep).await, Ok(true));
    assert_eq!(harness.listed(&owner, &chat).await, None);
    assert_eq!(delete(&owner, ChatArtifacts::Keep).await, Ok(true));
    assert_eq!(delete(&later, ChatArtifacts::Keep).await, Ok(false));
    assert_eq!(delete(&later, ChatArtifacts::Delete).await, Ok(false));
    assert_eq!(
        delete(&owner, ChatArtifacts::Delete).await,
        nothing(ConversationErrorCode::IdempotencyConflict)
    );
    assert_eq!(
        upkeep.rename(opened(&chat, &later), title("Gone")).await,
        nothing(ConversationErrorCode::ConversationDeleted)
    );
    assert_eq!(
        upkeep.archive(opened(&chat, &later), true).await,
        nothing(ConversationErrorCode::ConversationDeleted)
    );
}

async fn nobody_changes_a_chat_that_is_not_theirs(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "own");
    let other = harness.person("other", "take");
    let chat = harness.put(&owner, true);
    let nowhere = ConversationId::new("6ba7b810-9dad-41d1-80b4-00c04fd430c8").expect("an id");
    let upkeep = harness.upkeep();
    let before = harness.listed(&owner, &chat).await;
    let unseen = nothing(ConversationErrorCode::ConversationNotFound);

    for (chat, by) in [(&chat, &other), (&nowhere, &owner)] {
        assert_eq!(
            upkeep.rename(opened(chat, by), title("Taken")).await,
            unseen
        );
        assert_eq!(upkeep.archive(opened(chat, by), true).await, unseen);
        assert_eq!(
            upkeep.delete(opened(chat, by), ChatArtifacts::Delete).await,
            unseen
        );
    }
    assert!(before.is_some());
    assert_eq!(harness.listed(&owner, &chat).await, before);
}

async fn a_request_without_an_id_changes_nothing(harness: &dyn UpkeepHarness) {
    let owner = harness.person("person", "listing");
    let unnamed = harness.person("person", " ");
    let chat = harness.put(&owner, true);
    let upkeep = harness.upkeep();
    let before = harness.listed(&owner, &chat).await;
    let refused = nothing(ConversationErrorCode::InvalidRequest);

    assert_eq!(
        upkeep.rename(opened(&chat, &unnamed), title("Never")).await,
        refused
    );
    assert_eq!(upkeep.archive(opened(&chat, &unnamed), true).await, refused);
    assert_eq!(
        upkeep
            .delete(opened(&chat, &unnamed), ChatArtifacts::Keep)
            .await,
        refused
    );
    assert!(before.is_some());
    assert_eq!(harness.listed(&owner, &chat).await, before);
}
