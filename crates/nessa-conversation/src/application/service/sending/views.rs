use super::super::{to_its_end, ConversationService, LiveConversation};
use crate::application::agent_tools::derived_id;
use crate::application::{
    AgentToolSource, CardText, ConversationCaller, ConversationError, TextOnCard,
};
use nessa_agent_domain::agent_execution::prompts::{
    ArtifactId, UserMessage, ViewId, ViewPress, ViewVersion,
};
use nessa_agent_domain::agent_execution::sessions::{
    ViewBody, ViewIntent, ViewRecord, ViewRefused,
};
use nessa_agent_ports::agent_execution::sessions::{SessionSnapshot, ViewRecordError};
use nessa_projection::sent_by;
use nessa_session_view::agent_view::{
    self, is_page, PageAsk, PageFile, ViewAction, ViewContent, ViewKind, MAX_PAGE_BYTES,
};
use nessa_session_view::domain::ConversationId;
use tokio::sync::OwnedMutexGuard;

#[derive(Debug)]
pub enum ViewWriteError {
    Unavailable,
    NotSaved,
    Full,
    Unknown,
    Changed(u32),
    Ended,
    TimerStays,
    ToolsStay,
    BeingSent,
    PageUnknown,
    PageKind,
    PageTooLarge,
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
            Self::ToolsStay => "view_tools_stay",
            Self::BeingSent => "view_being_sent",
            Self::PageUnknown => "page_not_found",
            Self::PageKind => "page_not_html",
            Self::PageTooLarge => "page_too_large",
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

pub(in crate::application::service) fn view_of_call(
    source: &AgentToolSource,
    call: &str,
) -> ViewId {
    let id = derived_id(&(
        source.source.to_string(),
        source.execution.as_str(),
        call,
        "view",
    ));
    ViewId::read(&id.replace('-', "")).expect("a derived id is 32 hexadecimal digits")
}

fn suggests(body: &ViewBody) -> bool {
    serde_json::from_str::<ViewContent>(body.as_str())
        .is_ok_and(|content| content.kind == ViewKind::Tools)
}

fn timer_facts(body: &ViewBody) -> Option<agent_view::TimerFacts> {
    let content = serde_json::from_str(body.as_str()).ok()?;
    agent_view::checked(content).ok()?.timer
}

fn page_of(body: &ViewBody) -> Option<(ViewContent, PageAsk)> {
    let content = agent_view::checked(serde_json::from_str(body.as_str()).ok()?).ok()?;
    let page = content.page.clone()?;
    Some((content, page))
}

fn page_asked(body: &ViewBody) -> Option<ViewContent> {
    let (mut content, page) = page_of(body)?;
    content.page = Some(PageAsk { file: None, ..page });
    Some(content)
}

impl ConversationService {
    pub(super) async fn take_press(
        &self,
        live: &LiveConversation,
        message: &UserMessage,
    ) -> Result<Option<OwnedMutexGuard<()>>, ConversationError> {
        let Some(press) = message.press() else {
            return Ok(None);
        };
        let read = |snapshot: &SessionSnapshot| {
            let (content, action) = pressed(snapshot, press)?;
            message
                .text()
                .is_some_and(|text| text.as_str() == action.answer.as_str())
                .then_some(())
                .ok_or(ConversationError::InvalidInput)?;
            Ok((
                text_on(snapshot, &content, press.view(), press.words()),
                action.sends,
            ))
        };
        let session = live.agent.session();
        let first = session.read_snapshot(read).await;
        if first
            .unwrap_or(Err(ConversationError::Unavailable))?
            .0
            .is_none()
        {
            return Ok(None);
        }
        let deciding = self.inner.sending.cards.deciding.on(press.view()).await;
        let read = session.read_snapshot(read).await;
        let (text, sends) = read.unwrap_or(Err(ConversationError::Unavailable))?;
        let Some(text) = text else {
            return Ok(None);
        };
        match (self.stood(&text).await?, sends) {
            (CardText::Out { these_words: true }, true)
            | (CardText::NotOut | CardText::Unknown, false) => Ok(Some(deciding)),
            (CardText::NotOut | CardText::Unknown, true) => Err(ConversationError::InvalidInput),
            (CardText::Going | CardText::Out { .. }, _) => Err(ConversationError::ViewChanged),
        }
    }

    pub(in crate::application::service) async fn forget_sent_texts(
        &self,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        match &self.inner.sending.cards.texts {
            Some(texts) => texts.forget(chat).await,
            None => Ok(()),
        }
    }

    async fn stood(&self, text: &TextOnCard) -> Result<CardText, ConversationError> {
        match &self.inner.sending.cards.texts {
            Some(texts) => texts.stood(text).await,
            None => Ok(CardText::NotOut),
        }
    }

    pub async fn send_from_card<T, Begun: std::future::Future<Output = T>>(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        (view, version, words): (ViewId, ViewVersion, String),
        begin: impl FnOnce(TextOnCard) -> Begun,
    ) -> Result<T, ConversationError> {
        let _admission = self.admit().await?;
        self.admits_sender(&id, &caller).await?;
        self.prepare_restored_history(&id).await?;
        let (_owner, live) = self.resolve_opening(&id, &caller, true).await?;
        let _deciding = self.inner.sending.cards.deciding.on(view).await;
        let read = |snapshot: &SessionSnapshot| {
            let content = content_of(snapshot, view).ok_or(ConversationError::ViewChanged)?;
            let sends = content.actions.iter().find(|action| action.sends);
            let sends = sends.ok_or(ConversationError::InvalidInput)?;
            let press = ViewPress::new(view, version, &sends.id)
                .and_then(|press| press.showing(Some(&words)))
                .map_err(|_| ConversationError::InvalidInput)?;
            let (content, _) = pressed(snapshot, &press)?;
            text_on(snapshot, &content, view, Some(&words)).ok_or(ConversationError::InvalidInput)
        };
        let text = live.agent.session().read_snapshot(read).await;
        Ok(begin(text.unwrap_or(Err(ConversationError::Unavailable))?).await)
    }

    async fn agent_may_write(
        &self,
        live: &LiveConversation,
        view: ViewId,
    ) -> Result<Option<OwnedMutexGuard<()>>, ViewWriteError> {
        let read = |snapshot: &SessionSnapshot| {
            let content = content_of(snapshot, view)?;
            let heard = sent_by(&content, snapshot.last_presses().remove(&view)).is_some();
            text_on(snapshot, &content, view, None).filter(|_| !heard)
        };
        let session = live.agent.session();
        if session.read_snapshot(read).await.flatten().is_none() {
            return Ok(None);
        }
        let deciding = self.inner.sending.cards.deciding.on(view).await;
        let Some(text) = session.read_snapshot(read).await.flatten() else {
            return Ok(None);
        };
        match self.stood(&text).await {
            Ok(CardText::NotOut | CardText::Unknown) => Ok(Some(deciding)),
            Ok(CardText::Going | CardText::Out { .. }) => Err(ViewWriteError::BeingSent),
            Err(_) => Err(ViewWriteError::Unavailable),
        }
    }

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

    async fn with_its_page(
        &self,
        source: &AgentToolSource,
        call: &str,
        live: &LiveConversation,
        write: ViewWrite,
    ) -> Result<ViewWrite, ViewWriteError> {
        match write {
            ViewWrite::Show(body) => {
                let view = view_of_call(source, call);
                let read = |snapshot: &SessionSnapshot| {
                    snapshot.view(view).map(|record| record.body.clone())
                };
                let recorded = live.agent.session().read_snapshot(read).await.flatten();
                let body = match recorded.filter(|body| page_of(body).is_some()) {
                    Some(recorded) => recorded,
                    None => self.page_found(source, body).await?,
                };
                Ok(ViewWrite::Show(body))
            }
            ViewWrite::Change {
                view,
                if_revision,
                body,
            } => {
                let read = |snapshot: &SessionSnapshot| {
                    snapshot
                        .view(view)
                        .map(|record| (record.revision, record.body.clone()))
                };
                let held = live.agent.session().read_snapshot(read).await.flatten();
                let asked = page_asked(&body);
                let is_repeat = |held: &ViewBody| asked.is_some() && page_asked(held) == asked;
                let body = match held {
                    Some((revision, held))
                        if revision == if_revision.saturating_add(1) && is_repeat(&held) =>
                    {
                        held
                    }
                    _ => self.page_found(source, body).await?,
                };
                Ok(ViewWrite::Change {
                    view,
                    if_revision,
                    body,
                })
            }
            end @ ViewWrite::End { .. } => Ok(end),
        }
    }

    async fn page_found(
        &self,
        source: &AgentToolSource,
        body: ViewBody,
    ) -> Result<ViewBody, ViewWriteError> {
        let Some((mut content, page)) = page_of(&body) else {
            return Ok(body);
        };
        let asked = ArtifactId::read(&page.artifact_id).ok_or(ViewWriteError::PageUnknown)?;
        let artifact = self
            .linked_artifacts(&source.source)
            .await
            .map_err(|_| ViewWriteError::Unavailable)?
            .into_iter()
            .find(|artifact| artifact.id == asked)
            .ok_or(ViewWriteError::PageUnknown)?;
        if artifact.size == 0 || !is_page(&artifact.media_type) {
            return Err(ViewWriteError::PageKind);
        }
        if artifact.size > MAX_PAGE_BYTES {
            return Err(ViewWriteError::PageTooLarge);
        }
        content.page = Some(PageAsk {
            file: Some(PageFile {
                name: artifact.name,
                version: artifact.version,
                digest: artifact.digest.to_string(),
                size: artifact.size,
            }),
            ..page
        });
        let encoded = serde_json::to_string(&content).map_err(|_| ViewWriteError::Unavailable)?;
        ViewBody::new(encoded).map_err(|_| ViewWriteError::PageUnknown)
    }

    pub(in crate::application::service) async fn record_view(
        &self,
        source: &AgentToolSource,
        call: &str,
        write: ViewWrite,
    ) -> Result<ViewRecord, ViewWriteError> {
        let live = self
            .live(&source.source)
            .await
            .ok_or(ViewWriteError::Unavailable)?;
        let write = self.with_its_page(source, call, &live, write).await?;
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
        if shown.as_ref().is_some_and(|record| suggests(&record.body)) {
            return Err(ViewWriteError::ToolsStay);
        }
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
        let _deciding = match &write {
            ViewWrite::Show(_) => None,
            ViewWrite::Change { view, .. } | ViewWrite::End { view, .. } => {
                self.agent_may_write(&live, *view).await?
            }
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

fn content_of(snapshot: &SessionSnapshot, view: ViewId) -> Option<ViewContent> {
    let body = &snapshot.view(view)?.body;
    agent_view::checked(serde_json::from_str(body.as_str()).ok()?).ok()
}

fn pressed(
    snapshot: &SessionSnapshot,
    press: &ViewPress,
) -> Result<(ViewContent, ViewAction), ConversationError> {
    snapshot
        .admit_press(press)
        .map_err(|_| ConversationError::ViewChanged)?;
    let content = content_of(snapshot, press.view()).ok_or(ConversationError::InvalidInput)?;
    let last = snapshot.last_presses().remove(&press.view());
    if sent_by(&content, last).is_some() {
        return Err(ConversationError::ViewChanged);
    }
    let action = content
        .action(press.action())
        .filter(|_| press.words().is_none_or(|words| content.may_show(words)))
        .cloned()
        .ok_or(ConversationError::InvalidInput)?;
    Ok((content, action))
}

fn text_on(
    snapshot: &SessionSnapshot,
    content: &ViewContent,
    view: ViewId,
    words: Option<&str>,
) -> Option<TextOnCard> {
    content.actions.iter().find(|action| action.sends)?;
    let message = content.message.as_ref()?;
    Some(TextOnCard {
        card: format!("{view}:{}", snapshot.view(view)?.written_at()),
        address: message.address.clone()?,
        words: words.unwrap_or(&message.text).to_owned(),
    })
}
