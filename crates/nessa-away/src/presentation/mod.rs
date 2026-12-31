mod chat_copies;
mod chat_places;
mod folder_calls;
mod handovers;
mod worktree_list;
mod worktree_settings;

pub use chat_copies::ChatCopiesArea;
pub use chat_places::ChatPlacesArea;
pub use folder_calls::FolderCallsArea;
pub use handovers::HandoversArea;
pub use worktree_list::WorktreeListArea;
pub use worktree_settings::WorktreeSettingsArea;

use crate::{application::Asker, domain::AwayError};
use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::SharedRefusal;

fn asker(caller: &Caller) -> Asker<'_> {
    Asker {
        organization: caller.organization().as_str(),
        principal: caller.principal().as_str(),
    }
}

const LONGEST_REQUEST: usize = 256;

fn chat_of<E>(request: &str, chat: &str) -> Result<String, Refused<E>> {
    let is_fit = (1..=LONGEST_REQUEST).contains(&request.len());
    let chat = nessa_conversation_core::ConversationId::new(chat);
    match chat {
        Ok(chat) if is_fit => Ok(chat.to_string()),
        _ => Err(Refused::Shared(SharedRefusal::InvalidRequest)),
    }
}

fn logged(what: &str, chat: &str, error: &AwayError) {
    tracing::warn!(chat, what, %error, "a chat's move was refused");
}
