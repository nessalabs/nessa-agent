use async_trait::async_trait;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{ConversationError, ConversationService};
use nessa_projection::transcript::{SessionIdentity, TranscriptAttachmentRange, TranscriptPage};

use super::not_answered;
use crate::door::Opened;
use crate::reading::{ChatHistory, Pages, Unread};
use crate::refusals::NotRun;

impl Unread {
    pub fn failed(method: &'static str, error: ConversationError) -> Self {
        Self::NotRun(not_answered(method)(error))
    }
}

pub struct ServiceHistory(pub ConversationService);

#[async_trait]
impl ChatHistory for ServiceHistory {
    async fn turn_now(&self, chat: Opened) -> Result<Option<String>, NotRun> {
        self.0
            .active_execution(chat.chat, chat.acting)
            .await
            .map_err(not_answered(names::CONVERSATION_PEEK))
    }

    async fn transcript(&self, chat: Opened, pages: Pages) -> Result<TranscriptPage, NotRun> {
        let saying = pages.saying.as_deref();
        let method = match saying {
            Some(_) => names::CONVERSATION_SEARCH_TRANSCRIPT,
            None => names::CONVERSATION_READ_TRANSCRIPT,
        };
        let (Opened { chat, acting }, Pages { before, most, .. }) = (&chat, &pages);
        self.0
            .read_transcript(chat, acting, *before, *most, pages.tools, saying)
            .await
            .map_err(not_answered(method))
    }

    async fn file(
        &self,
        chat: Opened,
        file: String,
        offset: u64,
    ) -> Result<TranscriptAttachmentRange, NotRun> {
        self.0
            .read_attachment(&chat.chat, &chat.acting, &file, offset)
            .await
            .map_err(not_answered(names::CONVERSATION_READ_ATTACHMENT))
    }

    async fn who(&self, chat: Opened) -> Result<SessionIdentity, NotRun> {
        self.0
            .whoami(&chat.chat, &chat.acting)
            .await
            .map_err(not_answered(names::CONVERSATION_WHOAMI))
    }
}
