use super::super::{ConversationError, ConversationService};
use super::tool_names::SCREEN_TOOLS;
use crate::application::{
    AgentToolSource, AttachmentRelease, AttachmentReleaseCause, ChatScreenOffers, HeldRange,
    NotAsked, ScreenAsks, ScreenClickRecord, ScreenReach, ScreenTurn, ScreenUseAuditRecord,
    ScreenUseOutcome,
};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_engine::agent_execution::sessions::SessionManager;
use nessa_agent_ports::agent_execution::sessions::PublishedFile;
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::OwnerAsk;
use nessa_workspace_windows::{
    limits::MAX_PICTURE_BYTES, ClickFound, ScreenAction, ScreenAnswer, ScreenField, ScreenPicture,
};
use std::{sync::Arc, time::Duration};

const NOT_PICTURED: &str = "not_pictured";
pub const SCREEN_READ_TIMEOUT: Duration = Duration::from_secs(10);
pub const SCREEN_TYPE_TIMEOUT: Duration = Duration::from_secs(30);
pub const SCREEN_LOOK_TIMEOUT: Duration = Duration::from_secs(20);
pub const SCREEN_CLICK_TIMEOUT: Duration = Duration::from_secs(55);

#[derive(Debug, PartialEq, Eq)]
pub enum ScreenUsed {
    Field(ScreenField),
    Shown,
    Clicked(ClickFound),
    Looked { media_type: String, bytes: Vec<u8> },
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

    pub(in crate::application::service) fn bind_screen_offers(
        &self,
        id: &ConversationId,
        manager: &SessionManager,
    ) {
        manager.bind_turn_offers(Arc::new(ChatScreenOffers {
            asks: self.screen_asks(),
            conversation: id.clone(),
        }));
    }

    pub(super) fn screen_reach(
        &self,
        tool: &str,
        conversation: &ConversationId,
        execution: &str,
    ) -> Option<ScreenReach> {
        let turn = ScreenTurn {
            conversation: conversation.clone(),
            execution: execution.to_owned(),
        };
        let asks = &self.inner.tools.screen_asks;
        let offered = SCREEN_TOOLS.contains(&tool).then(|| asks.offered(&turn));
        offered.flatten().map(|screen| screen.reach)
    }

    async fn picture(
        &self,
        admitted: &AgentToolSource,
        picture: ScreenPicture,
    ) -> Option<ScreenUsed> {
        let ScreenPicture {
            digest,
            media_type,
            size,
        } = picture;
        let digest = Sha256Digest::parse(&digest).ok()?;
        let file = PublishedFile::new(digest, MediaType::parse(&media_type).ok()?, size).ok()?;
        let (chat, by) = (admitted.conversation(), admitted.caller());
        let attachments = self.inner.attachments.as_ref()?;
        let read = attachments.read_held_whole(HeldRange {
            organization_id: by.organization_id.clone(),
            principal_id: admitted.asked_of().as_str().to_owned(),
            conversation_id: chat.clone(),
            file: file.clone(),
            offset: 0,
            max_bytes: MAX_PICTURE_BYTES,
        });
        let bytes = nessa_timer::clock::timeout(SCREEN_READ_TIMEOUT, read).await;
        if let Some(live) = self.live(chat).await {
            let release = AttachmentRelease {
                organization_id: by.organization_id,
                conversation_id: chat.clone(),
                cause: AttachmentReleaseCause::PictureSeen,
                initiator_principal_id: by.principal_id,
                initiator_surface_id: by.surface_id,
                correlation_id: by.action_id,
            };
            let let_go = |file| async move { attachments.release_file(release, &file).await };
            let session = live.agent.session();
            if let Some(Err(error)) = session.release_unnamed(&file, let_go).await {
                tracing::warn!(conversation = %chat, ?error, "a picture of the screen was not let go of");
            }
        }
        bytes
            .ok()?
            .ok()
            .map(|bytes| ScreenUsed::Looked { media_type, bytes })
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
            ScreenAction::Look => SCREEN_LOOK_TIMEOUT,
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
            ScreenAction::Look => (Err(ScreenUseError::Refused(NOT_PICTURED)), NOT_PICTURED),
        };
        let looking = matches!(action, ScreenAction::Look).then(|| asks.look(&turn));
        let asked = match looking.transpose() {
            Ok(looking) => asks.ask(&turn, action).map(|answer| (answer, looking)),
            Err(refused) => Err(refused),
        };
        let (done, code) = match asked {
            Err(NotAsked::Gone) => (Err(ScreenUseError::Refused("over")), "over"),
            Err(NotAsked::Busy) => (Err(ScreenUseError::Refused("busy")), "busy"),
            Ok((answer, _looking)) => match nessa_timer::clock::timeout(timeout, answer).await {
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
                        ScreenAnswer::Looked(picture) if wants == "look" => {
                            match self.picture(admitted, picture).await {
                                Some(seen) => (Ok(seen), ""),
                                None => lost,
                            }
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
