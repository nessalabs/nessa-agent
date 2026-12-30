use std::{future::Future, pin::Pin};

use nessa_conversation_core::ConversationId;

use super::{Companion, CompanionKey, CompanionOwner, CompanionWords, ConversationFuture};

pub const SERVICES_VIEW: &str = "services";

pub type Still = Box<dyn Send + Sync>;
pub type StillFuture<'a> = Pin<Box<dyn Future<Output = Option<Still>> + Send + 'a>>;

pub trait ChatServices: Send + Sync {
    fn beside(&self, chat: &ConversationId) -> Option<CompanionWords>;

    fn stays_still<'a>(&'a self, chat: &'a ConversationId) -> StillFuture<'a>;

    fn chat_left<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()>;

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
