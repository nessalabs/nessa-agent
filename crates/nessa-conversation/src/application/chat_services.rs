use nessa_conversation_core::ConversationId;

use super::{Companion, CompanionKey, CompanionOwner, CompanionWords, ConversationFuture};

pub const SERVICES_VIEW: &str = "services";

pub trait ChatServices: Send + Sync {
    fn beside(&self, chat: &ConversationId) -> Option<CompanionWords>;

    fn chat_goes<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()>;
}

pub(super) fn companion(words: CompanionWords) -> Companion {
    Companion {
        key: CompanionKey {
            owner: CompanionOwner::Nessa,
            view: SERVICES_VIEW.to_owned(),
        },
        words,
    }
}
