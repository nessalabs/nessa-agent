use super::super::{ConversationError, ConversationService};
use crate::application::{
    AgentToolSource, NotAsked, ScreenAsks, ScreenTurn, ScreenUseAuditRecord, ScreenUseOutcome,
};
use nessa_workspace_windows::{ScreenAction, ScreenAnswer, ScreenField};
use std::{sync::Arc, time::Duration};

pub const SCREEN_READ_TIMEOUT: Duration = Duration::from_secs(10);
pub const SCREEN_TYPE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub enum ScreenUseError {
    Conversation(ConversationError),
    Refused(&'static str),
    Unsure,
}

impl ConversationService {
    pub fn screen_asks(&self) -> Arc<ScreenAsks> {
        self.inner.tools.screen_asks.clone()
    }

    pub async fn use_screen(
        &self,
        admitted: &AgentToolSource,
        call: &str,
        action: ScreenAction,
    ) -> Result<ScreenField, ScreenUseError> {
        let audit = self.inner.tools.screen_use_audit.clone();
        let audit = audit.ok_or(ScreenUseError::Conversation(ConversationError::Audit))?;
        let asks = &self.inner.tools.screen_asks;
        let (letters, timeout) = match &action {
            ScreenAction::Read => (0, SCREEN_READ_TIMEOUT),
            ScreenAction::Type { text, .. } => (text.chars().count(), SCREEN_TYPE_TIMEOUT),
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
        let types = letters > 0;
        let lost = || {
            if types {
                (Err(ScreenUseError::Unsure), "unsure")
            } else {
                (Err(ScreenUseError::Refused("app_silent")), "app_silent")
            }
        };
        let (done, code) = match asks.ask(&turn, action) {
            Err(NotAsked::Gone) => (Err(ScreenUseError::Refused("over")), "over"),
            Err(NotAsked::Busy) => (Err(ScreenUseError::Refused("busy")), "busy"),
            Ok(answer) => match nessa_timer::clock::timeout(timeout, answer).await {
                Ok(Ok(ScreenAnswer::Read(field))) if !types => (Ok(field), ""),
                Ok(Ok(ScreenAnswer::Typed(field))) if types => (Ok(field), ""),
                Ok(Ok(ScreenAnswer::Refused { code })) => {
                    (Err(ScreenUseError::Refused(code)), code)
                }
                _ => lost(),
            },
        };
        record.outcome = match &done {
            Ok(_) => ScreenUseOutcome::Done,
            Err(ScreenUseError::Unsure) => ScreenUseOutcome::Unconfirmed { code: code.into() },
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
