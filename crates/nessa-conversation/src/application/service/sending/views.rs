use super::super::{to_its_end, ConversationService};
use crate::application::agent_tools::derived_id;
use crate::application::{AgentToolSource, ConversationError};
use nessa_agent_domain::agent_execution::prompts::{UserMessage, ViewId, ViewPress};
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
    TimerStays,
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
            Self::TimerStays => "view_timer_stays",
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

const _: () = assert!(
    ViewPress::MAX_WORDS_BYTES == 4 * agent_view::MAX_VIEW_TEXT_CHARS,
    "a press carries any words a card may show"
);

fn view_of_call(source: &AgentToolSource, call: &str) -> ViewId {
    let id = derived_id(&(
        source.source.to_string(),
        source.execution.as_str(),
        call,
        "view",
    ));
    ViewId::read(&id.replace('-', "")).expect("a derived id is 32 hexadecimal digits")
}

fn timer_facts(body: &ViewBody) -> Option<agent_view::TimerFacts> {
    let content = serde_json::from_str(body.as_str()).ok()?;
    agent_view::checked(content).ok()?.timer
}

impl ConversationService {
    pub async fn agent_record_view(
        &self,
        source: &AgentToolSource,
        call: &str,
        write: ViewWrite,
    ) -> Result<ViewRecord, ViewWriteError> {
        let (service, source, call) = (self.clone(), source.clone(), call.to_owned());
        to_its_end(async move { service.record_view(&source, &call, write).await })
            .await
            .map_err(|_| ViewWriteError::Unavailable)?
    }

    async fn record_view(
        &self,
        source: &AgentToolSource,
        call: &str,
        write: ViewWrite,
    ) -> Result<ViewRecord, ViewWriteError> {
        let live = self
            .live(&source.source)
            .await
            .ok_or(ViewWriteError::Unavailable)?;
        let asked = match &write {
            ViewWrite::Show(body) | ViewWrite::Change { body, .. } => timer_facts(body),
            ViewWrite::End { .. } => None,
        };
        let shown = match &write {
            ViewWrite::Show(_) => None,
            ViewWrite::Change { view, .. } | ViewWrite::End { view, .. } => {
                let read = |snapshot: &SessionSnapshot| snapshot.view(*view).cloned();
                live.agent.session().read_snapshot(read).await.flatten()
            }
        };
        let is_timer = shown
            .as_ref()
            .is_some_and(|record| timer_facts(&record.body).is_some());
        let started = match (&write, shown, asked) {
            (ViewWrite::Show(_), _, Some(facts)) => {
                let view = view_of_call(source, call);
                self.start_view_timer(source, call, &view, facts).await?;
                Some(view)
            }
            (ViewWrite::Change { .. }, _, asked) if is_timer || asked.is_some() => {
                return Err(ViewWriteError::TimerStays);
            }
            (ViewWrite::End { view, .. }, Some(record), _) if is_timer => {
                self.cancel_view_timer(source, call, view).await?;
                return Ok(record);
            }
            _ => None,
        };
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
        if let (Some(view), Err(ViewRecordError::NotLoaded | ViewRecordError::Refused(_))) =
            (started, &recorded)
        {
            self.drop_view_timer(&source.source, &view).await;
        }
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
        .filter(|content| press.words().is_none_or(|words| content.may_show(words)))
        .and_then(|content| Some(content.action(press.action())?.answer.clone()))
        .is_some_and(|answer| {
            message
                .text()
                .is_some_and(|text| text.as_str() == answer.as_str())
        });
    answers.then_some(()).ok_or(ConversationError::InvalidInput)
}
