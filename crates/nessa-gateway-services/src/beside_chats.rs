use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use nessa_conversation::application::{
    derived_id, ChatServices, CompanionWords, ConversationError, ConversationFuture,
    ConversationService, Still, StillFuture,
};
use nessa_conversation_core::ConversationId;
use nessa_services::{
    application::Services,
    domain::{Service, State},
};
use nessa_session_view::view::CompanionLends;

pub struct BesideChats(pub Services);

impl BesideChats {
    pub fn of(services: Option<&Services>) -> Option<Arc<dyn ChatServices>> {
        services.map(|services| Arc::new(Self(services.clone())) as _)
    }
}

fn counted(count: usize, word: &str) -> String {
    format!("{count} {word}")
}

fn beside(services: &[Service]) -> Option<CompanionWords> {
    if services.is_empty() {
        return None;
    }
    let states: Vec<_> = services.iter().map(|service| service.run.state()).collect();
    let running = states.iter().filter(|state| !state.is_over()).count();
    let failed = states.iter().filter(|state| fell_over(**state)).count();
    let status = match (running, failed) {
        (0, 0) => "Stopped".to_owned(),
        (0, failed) => counted(failed, "not running"),
        (running, 0) => counted(running, "running"),
        (running, failed) => format!(
            "{}, {}",
            counted(running, "running"),
            counted(failed, "not running")
        ),
    };
    Some(CompanionWords {
        at: Some(marked(services)),
        title: "Services".to_owned(),
        status: Some(status),
        lends: CompanionLends::default(),
    })
}

fn fell_over(state: State) -> bool {
    matches!(state, State::Failed | State::Ended { .. })
}

fn marked(services: &[Service]) -> String {
    let marks: Vec<_> = services
        .iter()
        .map(|service| {
            let run = service.run;
            (
                service.id.as_str(),
                run.number(),
                format!("{:?}", run.state()),
            )
        })
        .collect();
    derived_id(&marks)
}

impl ChatServices for BesideChats {
    fn beside(&self, chat: &ConversationId) -> Option<CompanionWords> {
        beside(&self.0.of_chat(chat))
    }

    fn stays_still<'a>(&'a self, chat: &'a ConversationId) -> StillFuture<'a> {
        Box::pin(async move {
            let still = self.0.stays_still(chat).await;
            still.map(|still| Box::new(still) as Still)
        })
    }

    fn chat_left<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            self.0.chat_left(chat).await.map_err(|why| {
                tracing::warn!(%chat, ?why, "the services of a chat that left could not be ended");
                ConversationError::Unavailable
            })
        })
    }

    fn chat_goes<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            self.0.chat_goes(chat).await.map_err(|why| {
                tracing::warn!(%chat, ?why, "a deleted chat's services could not be ended");
                ConversationError::Unavailable
            })
        })
    }
}

pub(crate) async fn keep_told(services: &Services, chats: &ConversationService) {
    tokio::join!(end_of_gone_chats(services, chats), tell(services, chats));
}

async fn end_of_gone_chats(services: &Services, chats: &ConversationService) {
    for chat in services.standing().into_keys() {
        if let Ok(true) = chats.is_gone(&chat).await {
            if let Err(why) = services.chat_goes(&chat).await {
                tracing::warn!(%chat, ?why, "services of a chat that is gone could not be ended");
            }
        }
    }
}

async fn tell(services: &Services, chats: &ConversationService) {
    let mut changes = services.changes();
    let mut told: HashMap<ConversationId, String> = HashMap::new();
    loop {
        let standing = services.standing();
        let now: HashMap<_, _> = standing
            .iter()
            .map(|(chat, services)| (chat.clone(), marked(services)))
            .collect();
        let chats_seen: HashSet<_> = told.keys().chain(now.keys()).collect();
        for chat in chats_seen {
            if told.get(chat) != now.get(chat) {
                chats.beside_chat_changed(chat);
            }
        }
        told = now;
        if changes.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../tests/beside_chats/mod.rs"]
mod tests;
