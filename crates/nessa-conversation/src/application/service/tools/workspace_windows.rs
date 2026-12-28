use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    CommandRefusal, RequestShape, WindowControlAuditRecord, WindowControlOutcome, WindowControlVia,
    WorkspaceWindows,
};
use crate::domain::ConversationRefusal;
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_types::agents::AgentId;
use nessa_workspace_windows::{
    PaneContent, PublishedWindow, WindowAction, WindowAnswer, WindowCannot,
};
use std::{collections::HashMap, sync::Arc, time::Duration};

pub const WINDOW_ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

pub const WINDOW_HELD_WAIT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowTarget<'a> {
    Named(&'a str),
    Showing(&'a ConversationId),
    Newest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowControlled {
    pub window_id: String,
    pub revision: u64,
    pub changed: bool,
}

#[derive(Debug)]
pub enum WindowControlError {
    Conversation(ConversationError),
    ConversationNotFound,
    NoWindow,
    Busy,
    NotAnswering,
    Refused(WindowCannot),
    Unsure(Box<WindowControlError>),
}

impl WindowControlError {
    pub fn code(&self) -> String {
        match self {
            Self::Conversation(error) => crate::application::error_code(error).as_str().to_owned(),
            Self::ConversationNotFound => "session_not_found".into(),
            Self::NoWindow => "window_unavailable".into(),
            Self::Busy => "window_busy".into(),
            Self::NotAnswering => "window_not_answering".into(),
            Self::Refused(why) => why.code().into(),
            Self::Unsure(why) => why.code(),
        }
    }
}

fn unsure(why: WindowControlError) -> WindowControlError {
    WindowControlError::Unsure(Box::new(why))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneConversation {
    Shown {
        title: Option<String>,
        agent: Option<AgentId>,
        model: String,
    },
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowReading {
    pub windows: Vec<PublishedWindow>,
    pub conversations: HashMap<ConversationId, PaneConversation>,
}

impl ConversationService {
    pub fn workspace_windows(&self) -> Arc<WorkspaceWindows> {
        self.inner.tools.workspace_windows.clone()
    }

    pub async fn open_windows(
        &self,
        caller: &ConversationCaller,
        owner: &PrincipalId,
    ) -> Result<Vec<PublishedWindow>, ConversationError> {
        let _admission = self.admit().await?;
        self.admitted_windows(caller, owner)
    }

    fn admitted_windows(
        &self,
        caller: &ConversationCaller,
        owner: &PrincipalId,
    ) -> Result<Vec<PublishedWindow>, ConversationError> {
        match self.workspace_decision(caller, owner, AccessAction::WorkspaceRead) {
            AccessDecision::Allow { .. } => {}
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                return Err(ConversationError::Unavailable)
            }
            AccessDecision::Deny(_) => return Err(ConversationError::NotFound),
        }
        Ok(self
            .inner
            .tools
            .workspace_windows
            .of(&caller.organization_id, owner))
    }

    fn workspace_decision(
        &self,
        caller: &ConversationCaller,
        owner: &PrincipalId,
        action: AccessAction,
    ) -> AccessDecision {
        self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &nessa_auth_ports::domain::AppNamespace::DEFAULT,
            },
            action,
            resource: AccessResource::Workspace {
                organization: &caller.organization_id,
                owner,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    }

    pub async fn read_windows(
        &self,
        caller: &ConversationCaller,
    ) -> Result<WindowReading, ConversationError> {
        let _admission = self.admit().await?;
        let windows = self.admitted_windows(caller, &caller.principal_id)?;
        let mut conversations = HashMap::new();
        for published in &windows {
            for place in published.window.places() {
                let PaneContent::Conversation(id) = place.pane.content() else {
                    continue;
                };
                if conversations.contains_key(id) {
                    continue;
                }
                let described = self.pane_conversation(id, caller).await?;
                conversations.insert(id.clone(), described);
            }
        }
        Ok(WindowReading {
            windows,
            conversations,
        })
    }

    pub fn bind_window_control_audit(
        &self,
        audit: Arc<dyn crate::application::WindowControlAudit>,
    ) {
        assert!(
            self.inner.tools.window_control_audit.set(audit).is_ok(),
            "window_control_audit wired once"
        );
    }

    pub async fn control_window(
        &self,
        caller: &ConversationCaller,
        via: WindowControlVia,
        target: WindowTarget<'_>,
        action: WindowAction,
    ) -> Result<WindowControlled, WindowControlError> {
        let owner = via.owner(caller);
        let audit = self
            .inner
            .tools
            .window_control_audit
            .get()
            .cloned()
            .ok_or(WindowControlError::Conversation(ConversationError::Audit))?;
        let mut record = WindowControlAuditRecord {
            operation_id: uuid::Uuid::new_v4().to_string(),
            caller: caller.clone(),
            via: via.clone(),
            window_id: None,
            action: action.clone(),
            policies: Vec::new(),
            outcome: WindowControlOutcome::Requested,
        };
        let refused = |mut record: WindowControlAuditRecord, error: WindowControlError| {
            let audit = audit.clone();
            async move {
                record.outcome = WindowControlOutcome::Refused { code: error.code() };
                audit
                    .record(record)
                    .await
                    .map_err(WindowControlError::Conversation)?;
                Err(error)
            }
        };
        let window = {
            let _admission = self
                .admit()
                .await
                .map_err(|halt| WindowControlError::Conversation(halt.into()))?;
            match self.workspace_decision(caller, owner, AccessAction::WorkspaceControl) {
                AccessDecision::Allow { policies } => record.policies = policies,
                AccessDecision::Deny(AccessDenial::Unavailable) => {
                    let error = WindowControlError::Conversation(ConversationError::Unavailable);
                    return refused(record, error).await;
                }
                AccessDecision::Deny(_) => {
                    let error = WindowControlError::Conversation(ConversationError::NotFound);
                    return refused(record, error).await;
                }
            }
            if let Some(conversation) = action.conversation() {
                match self.pane_conversation(conversation, caller).await {
                    Ok(PaneConversation::Shown { .. }) => {}
                    Ok(PaneConversation::Unavailable) => {
                        return refused(record, WindowControlError::ConversationNotFound).await
                    }
                    Err(error) => {
                        return refused(record, WindowControlError::Conversation(error)).await
                    }
                }
            }
            let windows = self
                .inner
                .tools
                .workspace_windows
                .of(&caller.organization_id, owner);
            let chosen = match target {
                WindowTarget::Named(id) => windows.into_iter().find(|window| window.id == id),
                WindowTarget::Showing(conversation) => {
                    let showing = windows.iter().position(|window| {
                        window.window.places().iter().any(|place| {
                            matches!(place.pane.content(), PaneContent::Conversation(id) if id == conversation)
                        })
                    });
                    let index = showing.unwrap_or(0);
                    windows.into_iter().nth(index)
                }
                WindowTarget::Newest => windows.into_iter().next(),
            };
            let Some(window) = chosen else {
                return refused(record, WindowControlError::NoWindow).await;
            };
            window.id
        };
        record.window_id = Some(window.clone());
        audit
            .record(record.clone())
            .await
            .map_err(WindowControlError::Conversation)?;
        let answer = match self.inner.tools.workspace_windows.command(
            &caller.organization_id,
            owner,
            &window,
            action,
        ) {
            Ok(answer) => answer,
            Err(CommandRefusal::Gone) => {
                return refused(record, WindowControlError::NoWindow).await
            }
            Err(CommandRefusal::Busy) => return refused(record, WindowControlError::Busy).await,
        };
        let unconfirmed = |mut record: WindowControlAuditRecord, error: WindowControlError| {
            let audit = audit.clone();
            async move {
                record.outcome = WindowControlOutcome::Unconfirmed { code: error.code() };
                audit
                    .record(record)
                    .await
                    .map_err(|error| unsure(WindowControlError::Conversation(error)))?;
                Err(unsure(error))
            }
        };
        let answered = match nessa_timer::clock::timeout(WINDOW_ANSWER_TIMEOUT, answer).await {
            Ok(Ok(answered)) => answered,
            Ok(Err(_)) => return unconfirmed(record, WindowControlError::NoWindow).await,
            Err(_) => return unconfirmed(record, WindowControlError::NotAnswering).await,
        };
        let (revision, changed) = match answered {
            WindowAnswer::Applied { revision } => (revision, true),
            WindowAnswer::Unchanged { revision } => (revision, false),
            WindowAnswer::Refused(why) => {
                return refused(record, WindowControlError::Refused(why)).await
            }
        };
        let held = self.inner.tools.workspace_windows.published(
            &caller.organization_id,
            owner,
            &window,
            revision,
        );
        let _ = nessa_timer::clock::timeout(WINDOW_HELD_WAIT, held).await;
        record.outcome = if changed {
            WindowControlOutcome::Applied { revision }
        } else {
            WindowControlOutcome::Unchanged { revision }
        };
        audit
            .record(record)
            .await
            .map_err(|error| unsure(WindowControlError::Conversation(error)))?;
        Ok(WindowControlled {
            window_id: window,
            revision,
            changed,
        })
    }

    async fn pane_conversation(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<PaneConversation, ConversationError> {
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(PaneConversation::Unavailable);
        };
        match self.access().admit_to(
            AccessAction::Read,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        ) {
            Ok(()) => {}
            Err(ConversationRefusal::Unavailable) => return Err(ConversationError::Unavailable),
            Err(_) => return Ok(PaneConversation::Unavailable),
        }
        Ok(PaneConversation::Shown {
            title: self.title(id).await,
            agent: record.agent(),
            model: record.model().as_str().to_owned(),
        })
    }
}
