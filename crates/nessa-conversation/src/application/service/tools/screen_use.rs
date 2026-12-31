use super::super::{ConversationError, ConversationService};
use super::tool_names::SCREEN_TOOLS;
use crate::application::{
    AgentToolSource, NotAsked, ScreenAsks, ScreenClickRecord, ScreenTurn, ScreenUseAuditRecord,
    ScreenUseOutcome,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::OwnerAsk;
use nessa_workspace_windows::{ClickFound, ScreenAction, ScreenAnswer, ScreenField};
use std::{sync::Arc, time::Duration};

pub const SCREEN_READ_TIMEOUT: Duration = Duration::from_secs(10);
pub const SCREEN_TYPE_TIMEOUT: Duration = Duration::from_secs(30);
pub const SCREEN_CLICK_TIMEOUT: Duration = Duration::from_secs(55);

#[derive(Debug, PartialEq, Eq)]
pub enum ScreenUsed {
    Field(ScreenField),
    Shown,
    Clicked(ClickFound),
}

#[derive(Debug)]
pub enum ScreenUseError {
    Conversation(ConversationError),
    Refused(&'static str),
    Unsure,
    NotSureShown,
    NotClicked {
        code: &'static str,
        found: ClickFound,
    },
    NotSureClicked,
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
    ) -> Result<ScreenUsed, ScreenUseError> {
        let audit = self.inner.tools.screen_use_audit.clone();
        let audit = audit.ok_or(ScreenUseError::Conversation(ConversationError::Audit))?;
        let asks = &self.inner.tools.screen_asks;
        let letters = action.letters();
        let timeout = match &action {
            ScreenAction::Read | ScreenAction::Show { .. } => SCREEN_READ_TIMEOUT,
            ScreenAction::Type { .. } => SCREEN_TYPE_TIMEOUT,
            ScreenAction::Click(_) => SCREEN_CLICK_TIMEOUT,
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
            click: match &action {
                ScreenAction::Click(click) => Some(ScreenClickRecord {
                    name: click.name().into(),
                    reason: click.reason().into(),
                    kind: click.kind(),
                    found: None,
                }),
                _ => None,
            },
            outcome: ScreenUseOutcome::Requested,
        };
        audit
            .record(record.clone())
            .await
            .map_err(ScreenUseError::Conversation)?;
        let wants = action.name();
        let changes = matches!(action, ScreenAction::Type { .. } | ScreenAction::Click(_));
        let lost = match &action {
            ScreenAction::Type { .. } => (Err(ScreenUseError::Unsure), "unsure"),
            ScreenAction::Read => (Err(ScreenUseError::Refused("app_silent")), "app_silent"),
            ScreenAction::Show { .. } => (Err(ScreenUseError::NotSureShown), "not_shown"),
            ScreenAction::Click(_) => (Err(ScreenUseError::NotSureClicked), "unsure"),
        };
        let (done, code) = match asks.ask(&turn, action) {
            Err(NotAsked::Gone) => (Err(ScreenUseError::Refused("over")), "over"),
            Err(NotAsked::Busy) => (Err(ScreenUseError::Refused("busy")), "busy"),
            Ok(answer) => match nessa_timer::clock::timeout(timeout, answer).await {
                Ok(Ok(answer)) => {
                    let was_found = answer.found().cloned();
                    if let (Some(click), Some(found)) = (&mut record.click, was_found) {
                        click.found = Some(found);
                    }
                    match answer {
                        ScreenAnswer::Read(field) if wants == "read" => {
                            (Ok(ScreenUsed::Field(field)), "")
                        }
                        ScreenAnswer::Typed(field) if wants == "type" => {
                            (Ok(ScreenUsed::Field(field)), "")
                        }
                        ScreenAnswer::Shown if wants == "show" => (Ok(ScreenUsed::Shown), ""),
                        ScreenAnswer::Clicked(found) if wants == "click" => {
                            (Ok(ScreenUsed::Clicked(found)), "")
                        }
                        ScreenAnswer::Refused { code, found } => match found {
                            Some(found) if wants == "click" => {
                                (Err(ScreenUseError::NotClicked { code, found }), code)
                            }
                            _ => (Err(ScreenUseError::Refused(code)), code),
                        },
                        _ => lost,
                    }
                }
                _ => lost,
            },
        };
        record.outcome = match &done {
            Ok(_) => ScreenUseOutcome::Done,
            Err(
                ScreenUseError::Unsure
                | ScreenUseError::NotSureShown
                | ScreenUseError::NotSureClicked,
            ) => ScreenUseOutcome::Unconfirmed { code: code.into() },
            Err(_) => ScreenUseOutcome::Refused { code: code.into() },
        };
        match audit.record(record).await {
            Err(_)
                if changes
                    && !matches!(
                        done,
                        Err(ScreenUseError::Refused(_) | ScreenUseError::NotClicked { .. })
                    ) =>
            {
                Err(if wants == "click" {
                    ScreenUseError::NotSureClicked
                } else {
                    ScreenUseError::Unsure
                })
            }
            Err(error) => Err(ScreenUseError::Conversation(error)),
            Ok(()) => done,
        }
    }
}
