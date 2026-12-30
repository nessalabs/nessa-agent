use super::super::{ConversationError, ConversationService};
use super::tool_names::SCREEN_TOOLS;
use crate::application::{
    AgentToolSource, NotAsked, ScreenAsks, ScreenTurn, ScreenUseAuditRecord, ScreenUseOutcome,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::OwnerAsk;
use nessa_workspace_windows::{ScreenAction, ScreenAnswer, ScreenField};
use std::{sync::Arc, time::Duration};

pub const SCREEN_READ_TIMEOUT: Duration = Duration::from_secs(10);
pub const SCREEN_TYPE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub enum ScreenUseError {
    Conversation(ConversationError),
    Refused(&'static str),
    Unsure,
    NotSureShown,
}

impl ConversationService {
    pub fn screen_asks(&self) -> Arc<ScreenAsks> {
        self.inner.tools.screen_asks.clone()
    }

    pub async fn ask_owner_in(
        &self,
        turn: &AgentToolSource,
        ask: OwnerAsk,
    ) -> Result<(), ConversationError> {
        let (conversation, asked_of) = (turn.conversation(), turn.asked_of());
        let turn = ScreenTurn {
            conversation: conversation.clone(),
            execution: turn.execution().to_owned(),
        };
        self.keep_ask(conversation, asked_of, ask, None, Some(&turn))
            .await
            .map(|_| ())
    }

    pub(super) fn screen_offered(
        &self,
        tool: &str,
        conversation: &ConversationId,
        execution: &str,
    ) -> Option<bool> {
        let turn = ScreenTurn {
            conversation: conversation.clone(),
            execution: execution.to_owned(),
        };
        let asks = &self.inner.tools.screen_asks;
        SCREEN_TOOLS
            .contains(&tool)
            .then(|| asks.offered(&turn).is_some())
    }

    pub async fn use_screen(
        &self,
        admitted: &AgentToolSource,
        call: &str,
        action: ScreenAction,
    ) -> Result<Option<ScreenField>, ScreenUseError> {
        let audit = self.inner.tools.screen_use_audit.clone();
        let audit = audit.ok_or(ScreenUseError::Conversation(ConversationError::Audit))?;
        let asks = &self.inner.tools.screen_asks;
        let (letters, timeout) = match &action {
            ScreenAction::Read => (0, SCREEN_READ_TIMEOUT),
            ScreenAction::Type { text, .. } => (text.chars().count(), SCREEN_TYPE_TIMEOUT),
            ScreenAction::Show { text, copy, .. } => {
                let copied = copy.as_deref().map_or(0, |copy| copy.chars().count());
                (text.chars().count() + copied, SCREEN_READ_TIMEOUT)
            }
        };
        let turn = ScreenTurn {
            conversation: admitted.conversation().clone(),
            execution: admitted.execution().to_owned(),
        };
        let offered = asks.offered(&turn);
        let mut record = ScreenUseAuditRecord {
            operation_id: uuid::Uuid::new_v4().to_string(),
            caller: admitted.caller(),
            source: admitted.conversation().clone(),
            execution: admitted.execution().to_owned(),
            call: call.to_owned(),
            app: offered.map_or_else(String::new, |screen| screen.app),
            action: action.name(),
            letters,
            outcome: ScreenUseOutcome::Requested,
        };
        audit
            .record(record.clone())
            .await
            .map_err(ScreenUseError::Conversation)?;
        let types = matches!(action, ScreenAction::Type { .. });
        let shows = matches!(action, ScreenAction::Show { .. });
        let lost = match &action {
            ScreenAction::Type { .. } => (Err(ScreenUseError::Unsure), "unsure"),
            ScreenAction::Read => (Err(ScreenUseError::Refused("app_silent")), "app_silent"),
            ScreenAction::Show { .. } => (Err(ScreenUseError::NotSureShown), "not_shown"),
        };
        let (done, code) = match asks.ask(&turn, action) {
            Err(NotAsked::Gone) => (Err(ScreenUseError::Refused("over")), "over"),
            Err(NotAsked::Busy) => (Err(ScreenUseError::Refused("busy")), "busy"),
            Ok(answer) => match nessa_timer::clock::timeout(timeout, answer).await {
                Ok(Ok(ScreenAnswer::Read(field))) if !types && !shows => (Ok(Some(field)), ""),
                Ok(Ok(ScreenAnswer::Typed(field))) if types => (Ok(Some(field)), ""),
                Ok(Ok(ScreenAnswer::Shown)) if shows => (Ok(None), ""),
                Ok(Ok(ScreenAnswer::Refused { code })) => {
                    (Err(ScreenUseError::Refused(code)), code)
                }
                _ => lost,
            },
        };
        record.outcome = match &done {
            Ok(_) => ScreenUseOutcome::Done,
            Err(ScreenUseError::Unsure | ScreenUseError::NotSureShown) => {
                ScreenUseOutcome::Unconfirmed { code: code.into() }
            }
            Err(_) => ScreenUseOutcome::Refused { code: code.into() },
        };
        match audit.record(record).await {
            Err(_) if types && !matches!(done, Err(ScreenUseError::Refused(_))) => {
                Err(ScreenUseError::Unsure)
            }
            Err(error) => Err(ScreenUseError::Conversation(error)),
            Ok(()) => done,
        }
    }
}
