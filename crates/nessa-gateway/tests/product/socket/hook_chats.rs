use super::*;
use crate::conversation::application::ConversationLimits;
use crate::product::hook_chats::{ChatClosed, ChatsForHooks};
use nessa_session_view::domain::ConversationId;

async fn answer(grants: &[&str], with_chats: bool) -> Result<(), ChatClosed> {
    let (state, authority) = fixture(MembershipRole::Admin);
    let now = snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    *authority.snapshot.lock().unwrap() = now;
    let session = authenticate(&state).await;
    let state = if with_chats {
        let chats = conversation_support::fixture(ConversationLimits::default()).0;
        state.with_conversations(Arc::new(chats))
    } else {
        state
    };
    let nowhere = ConversationId::new("11111111-1111-4111-8111-111111111111").unwrap();
    ChatsForHooks::new(state).may_act(&session, &nowhere).await
}

#[tokio::test]
async fn a_hook_is_made_only_for_a_chat_its_person_may_write_in() {
    let owner = nessa_types::permissions::owner();
    let cloud_only = ["machines.read", "agents.read"];
    assert_eq!(answer(&cloud_only, true).await, Err(ChatClosed::Forbidden));
    assert_eq!(answer(&owner, true).await, Err(ChatClosed::NotFound));
    assert_eq!(answer(&owner, false).await, Err(ChatClosed::NotConfigured));
}
