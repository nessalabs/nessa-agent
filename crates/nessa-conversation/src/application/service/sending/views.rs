use super::super::ConversationService;
use crate::application::agent_tools::derived_id;
use crate::application::{AgentToolSource, ConversationError};
use nessa_agent_domain::agent_execution::prompts::{UserMessage, ViewId};
use nessa_agent_domain::agent_execution::sessions::{
    ViewBody, ViewIntent, ViewRecord, ViewRefused,
};
use nessa_agent_ports::agent_execution::sessions::{SessionSnapshot, ViewRecordError};
use nessa_session_view::agent_view;

#[derive(Debug)]
pub enum ViewWriteError {
    Unavailable,
    NotSaved,
    Full,
    Unknown,
    Changed(u32),
    Ended,
}

impl ViewWriteError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable => "view_unavailable",
            Self::NotSaved => "view_not_saved",
            Self::Full => "view_limit_reached",
            Self::Unknown => "view_not_found",
            Self::Changed(_) => "view_changed",
            Self::Ended => "view_ended",
        }
    }
}

impl From<ViewRecordError> for ViewWriteError {
    fn from(error: ViewRecordError) -> Self {
        match error {
            ViewRecordError::NotLoaded | ViewRecordError::Refused(ViewRefused::UnknownTurn) => {
                Self::Unavailable
            }
            ViewRecordError::Refused(ViewRefused::Full) => Self::Full,
            ViewRecordError::Refused(ViewRefused::UnknownView) => Self::Unknown,
            ViewRecordError::Refused(ViewRefused::Changed(revision)) => Self::Changed(revision),
            ViewRecordError::Refused(ViewRefused::Ended) => Self::Ended,
            ViewRecordError::Storage(_) => Self::NotSaved,
        }
    }
}

pub enum ViewWrite {
    Show(ViewBody),
    Change {
        view: ViewId,
        if_revision: u32,
        body: ViewBody,
    },
    End {
        view: ViewId,
        if_revision: u32,
    },
}

fn view_of_call(source: &AgentToolSource, call: &str) -> ViewId {
    let id = derived_id(&(
        source.source.to_string(),
        source.execution.as_str(),
        call,
        "view",
    ));
    ViewId::read(&id.replace('-', "")).expect("a derived id is 32 hexadecimal digits")
}

impl ConversationService {
    pub async fn agent_record_view(
        &self,
        source: &AgentToolSource,
        call: &str,
        write: ViewWrite,
    ) -> Result<ViewRecord, ViewWriteError> {
        let live = self
            .live(&source.source)
            .await
            .ok_or(ViewWriteError::Unavailable)?;
        let intent = match write {
            ViewWrite::Show(body) => ViewIntent::Show {
                view: view_of_call(source, call),
                body,
            },
            ViewWrite::Change {
                view,
                if_revision,
                body,
            } => ViewIntent::Change {
                view,
                if_revision,
                body,
            },
            ViewWrite::End { view, if_revision } => ViewIntent::End { view, if_revision },
        };
        let recorded = live
            .agent
            .session()
            .record_view(source.execution.clone(), intent)
            .await;
        self.inner.live_changes.publish(&source.source);
        recorded.map_err(ViewWriteError::from)
    }
}

pub(super) fn check_press(
    snapshot: &SessionSnapshot,
    message: &UserMessage,
) -> Result<(), ConversationError> {
    let Some(press) = message.press() else {
        return Ok(());
    };
    snapshot
        .admit_press(press)
        .map_err(|_| ConversationError::ViewChanged)?;
    let answers = snapshot
        .view(press.view())
        .and_then(|record| serde_json::from_str(record.body.as_str()).ok())
        .and_then(|body| agent_view::checked(body).ok())
        .and_then(|content| Some(content.action(press.action())?.answer.clone()))
        .is_some_and(|answer| {
            message
                .text()
                .is_some_and(|text| text.as_str() == answer.as_str())
        });
    answers.then_some(()).ok_or(ConversationError::InvalidInput)
}
