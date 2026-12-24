use super::{
    access::{not_admitted, request_turn},
    trying::backoff,
    view::{not_read, watched},
};
use crate::conversation::application::{
    conversation_session, project_events, validate_event_cursor, ConversationCaller,
    ConversationEventError, ConversationService, EventProgress, ThreadEvent,
};
use crate::product::{
    conversation::caller, read_access::admit_conversation, socket::admit_now,
    state::ProductRouteState,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{
    ChangeWatchState, CommittedChangeWatch, CommittedEventCursor, CommittedEventPage,
    CommittedEventReader, EventRead, EventReadError, EventReadLimits, EventStart, StorageError,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::{
    limits::{MAX_FOLLOWED_EVENT_KINDS, MIN_FOLLOWED_EVENT_KINDS},
    methods::names::CONVERSATION_FOLLOW_EVENTS,
    shapes::{ConversationEvent, ConversationEventKind, ConversationFollowEventsParams},
};
use nessa_gateway_follows::{Access, Followed, NotRead, Place, Read, Refusal, Row, Then, Woken};
use nessa_product_values::shapes::{ConversationErrorCode, FollowErrorCode};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde::{de::IntoDeserializer, Deserialize};
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub(crate) const MOST_EVENT_READERS: usize = 8;
const EVENTS_AT_ONCE: usize = 16;
const SAVED_BYTES_AT_ONCE: usize = 256 * 1024 * 1024;

pub(super) struct EventsAccess {
    pub state: ProductRouteState,
    pub session: AuthenticatedSession,
    pub conversation: ConversationId,
    pub follow_id: String,
}

#[async_trait]
impl Access for EventsAccess {
    type Caller = ConversationCaller;

    async fn admit(&self) -> Result<ConversationCaller, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let session = admit_now(&self.state, &self.session, CONVERSATION_FOLLOW_EVENTS)
            .await
            .map_err(not_admitted)?;
        admit_conversation(&self.state, &session, &self.conversation)
            .await
            .map_err(not_admitted)?;
        let caller = caller(&session, self.follow_id.clone());
        service(&self.state)?
            .authorize_read(&self.conversation, &caller)
            .await
            .map_err(|error| not_read(&error))?;
        Ok(caller)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::product) enum Fresh {
    First,
    Now,
}

struct Reading {
    _place: OwnedSemaphorePermit,
    reader: Box<dyn CommittedEventReader>,
    progress: EventProgress,
    at: Option<Place>,
}

pub(in crate::product) struct ChatEvents {
    state: ProductRouteState,
    conversation: ConversationId,
    fresh: Fresh,
    kinds: Vec<ConversationEventKind>,
    records: Result<CommittedChangeWatch, NotRead>,
    readers: Arc<Semaphore>,
    reading: Option<Reading>,
    tries: u32,
}

impl ChatEvents {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        conversation: ConversationId,
        asked: &ConversationFollowEventsParams,
        readers: &Arc<Semaphore>,
    ) -> Option<Self> {
        let fresh = match asked.from.as_deref() {
            None => Fresh::Now,
            Some("first") => Fresh::First,
            Some(_) => return None,
        };
        let kinds = asked.kinds.clone().unwrap_or_default();
        if asked.kinds.is_some() && !are_kinds(&kinds) {
            return None;
        }
        Some(Self {
            state: state.clone(),
            fresh,
            kinds,
            records: watched(state, &conversation),
            readers: readers.clone(),
            reading: None,
            tries: 0,
            conversation,
        })
    }

    #[cfg(test)]
    pub(in crate::product) fn reading_from(self, reader: Box<dyn CommittedEventReader>) -> Self {
        Self {
            reading: Some(Reading {
                _place: self.readers.clone().try_acquire_owned().unwrap(),
                reader,
                progress: EventProgress::new(&EventStart::Now),
                at: None,
            }),
            ..self
        }
    }

    fn begins(&self, after: Option<&Place>) -> EventStart {
        let session = conversation_session(&self.conversation);
        let after = after.and_then(|at| CommittedEventCursor::decode(&session, at.as_str()).ok());
        match (after, self.fresh) {
            (Some(cursor), _) => EventStart::After(cursor),
            (None, Fresh::First) => EventStart::Beginning,
            (None, Fresh::Now) => EventStart::Now,
        }
    }

    async fn reading(
        &mut self,
        caller: &ConversationCaller,
        after: Option<&Place>,
    ) -> Result<Reading, ConversationEventError> {
        if let Some(reading) = self.reading.take() {
            if reading.at.as_ref() == after {
                return Ok(reading);
            }
        }
        let place = self.readers.clone().try_acquire_owned();
        let place = place.map_err(|_| ConversationEventError::Events(EventReadError::Capacity))?;
        let start = self.begins(after);
        let resumes = matches!(start, EventStart::After(_));
        let progress = EventProgress::new(&start);
        let service = self.state.conversation.service.as_ref();
        let service = service.expect("access is asked of the service before each read");
        Ok(Reading {
            _place: place,
            reader: service
                .open_events(self.conversation.clone(), caller.clone(), start)
                .await?,
            progress,
            at: after.filter(|_| resumes).cloned(),
        })
    }

    async fn read_after(
        &mut self,
        caller: &ConversationCaller,
        after: Option<&Place>,
    ) -> Result<Read<ConversationEvent>, ConversationEventError> {
        let mut reading = self.reading(caller, after).await?;
        let limits = EventReadLimits::new(EVENTS_AT_ONCE, SAVED_BYTES_AT_ONCE);
        let limits = limits.expect("the limits of one read are fixed");
        let found = match reading.reader.read(limits).await {
            Ok(found) => found,
            Err(error) => {
                if matches!(error, EventReadError::Capacity) {
                    self.reading = Some(reading);
                }
                return Err(ConversationEventError::Events(error));
            }
        };
        if reading.progress.accept(&found).is_err() {
            return Err(ConversationEventError::Events(EventReadError::Closed));
        }
        let start = reading.at.is_none();
        let read = match found {
            EventRead::Preparing => Read {
                start,
                changes: Vec::new(),
                then: Then::ReadOn(reading.at.clone()),
            },
            EventRead::Page(page) => self.told(start, &page)?,
            EventRead::Idle(cursor) => {
                validate_event_cursor(&self.conversation, &cursor)?;
                rest(start, Vec::new(), &cursor)
            }
        };
        let (Then::ReadOn(at) | Then::Rest { place: at, .. }) = &read.then;
        reading.at.clone_from(at);
        let rests = matches!(read.then, Then::Rest { .. });
        if !rests || self.readers.available_permits() > 0 {
            self.reading = Some(reading);
        }
        Ok(read)
    }

    fn told(
        &self,
        start: bool,
        page: &CommittedEventPage,
    ) -> Result<Read<ConversationEvent>, ConversationEventError> {
        validate_event_cursor(&self.conversation, page.next())?;
        validate_event_cursor(&self.conversation, page.captured_head())?;
        let rows = project_events(&self.conversation, page.events())?
            .into_iter()
            .map(row)
            .filter(|row| self.kinds.is_empty() || self.kinds.contains(&row.change.kind))
            .collect();
        if page.next() == page.captured_head() {
            return Ok(rest(start, rows, page.next()));
        }
        Ok(Read {
            start,
            changes: rows,
            then: Then::ReadOn(Some(place(page.next()))),
        })
    }
}

#[async_trait]
impl Followed for ChatEvents {
    type Caller = ConversationCaller;
    type Change = ConversationEvent;

    async fn changed(&mut self) -> Woken {
        match &mut self.records {
            Ok(records) => match records.changed().await {
                ChangeWatchState::Dirty => Woken::Changed,
                ChangeWatchState::Closed => Woken::Closed,
            },
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        caller: &ConversationCaller,
        after: Option<&Place>,
    ) -> Result<Read<ConversationEvent>, NotRead> {
        self.records.as_ref().map_err(Clone::clone)?;
        let state = self.state.clone();
        let mut after = after;
        loop {
            let turn = request_turn(&state).await?;
            let error = match self.read_after(caller, after).await {
                Ok(read) => {
                    self.tries = 0;
                    return Ok(read);
                }
                Err(error) => error,
            };
            drop(turn);
            if after.is_some() && place_is_gone(&error) {
                after = None;
                continue;
            }
            let full = matches!(
                error,
                ConversationEventError::Events(EventReadError::Capacity)
            );
            let Some(wait) = backoff(full, self.tries) else {
                return Err(not_told(&error));
            };
            self.tries += 1;
            return Err(NotRead::Later(wait));
        }
    }
}

fn service(state: &ProductRouteState) -> Result<&Arc<ConversationService>, NotRead> {
    let service = state.conversation.service.as_ref();
    service.ok_or_else(|| refused(ConversationErrorCode::ConversationsNotConfigured.as_str()))
}

fn are_kinds(kinds: &[ConversationEventKind]) -> bool {
    let repeated = |at: usize| kinds[..at].contains(&kinds[at]);
    (MIN_FOLLOWED_EVENT_KINDS..=MAX_FOLLOWED_EVENT_KINDS).contains(&kinds.len())
        && !(0..kinds.len()).any(repeated)
}

fn place(cursor: &CommittedEventCursor) -> Place {
    Place::new(cursor.encode())
}

fn rest(
    start: bool,
    changes: Vec<Row<ConversationEvent>>,
    cursor: &CommittedEventCursor,
) -> Read<ConversationEvent> {
    Read {
        start,
        changes,
        then: Then::Rest {
            place: Some(place(cursor)),
            facts: Vec::new(),
            look_again: None,
        },
    }
}

fn row(event: ThreadEvent) -> Row<ConversationEvent> {
    let kind: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
        event.kind.into_deserializer();
    Row {
        place: Some(Place::new(event.cursor)),
        change: ConversationEvent {
            id: event.id,
            kind: ConversationEventKind::deserialize(kind).expect("every kind is in the contract"),
            execution_id: event.execution_id,
            tool_id: event.tool_id,
            name: event.name,
            status: event.status.map(str::to_owned),
            outcome: event.outcome.map(str::to_owned),
        },
    }
}

fn place_is_gone(error: &ConversationEventError) -> bool {
    matches!(
        error,
        ConversationEventError::Events(
            EventReadError::InvalidCursor
                | EventReadError::IdentityChanged
                | EventReadError::HistoryPruned
        )
    )
}

fn refused(code: &'static str) -> NotRead {
    NotRead::Refused(Refusal {
        code,
        details: None,
    })
}

fn not_told(error: &ConversationEventError) -> NotRead {
    let error = match error {
        ConversationEventError::Conversation(error) => return not_read(error),
        ConversationEventError::Gap => {
            return refused(FollowErrorCode::EventHistoryGap.as_str());
        }
        ConversationEventError::Events(error) => error,
    };
    match error {
        EventReadError::Unsupported => refused(FollowErrorCode::EventsUnsupported.as_str()),
        EventReadError::NotFound => refused(ConversationErrorCode::ConversationNotFound.as_str()),
        EventReadError::HistoryPruned => refused(FollowErrorCode::EventHistoryPruned.as_str()),
        EventReadError::ItemTooLarge => refused(FollowErrorCode::EventTooLarge.as_str()),
        EventReadError::Storage(StorageError::Corrupt(_)) => {
            refused(FollowErrorCode::EventHistoryGap.as_str())
        }
        EventReadError::Capacity => NotRead::Again(Some(SharedRefusal::Busy.into())),
        EventReadError::InvalidCursor
        | EventReadError::IdentityChanged
        | EventReadError::Closed
        | EventReadError::Storage(_) => NotRead::Again(Some(SharedRefusal::Unavailable.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::application::event_error_code;

    #[test]
    fn a_refused_follow_says_what_an_agents_read_says() {
        for error in [
            ConversationEventError::Gap,
            ConversationEventError::Events(EventReadError::Unsupported),
            ConversationEventError::Events(EventReadError::NotFound),
            ConversationEventError::Events(EventReadError::HistoryPruned),
            ConversationEventError::Events(EventReadError::ItemTooLarge),
            ConversationEventError::Events(EventReadError::Storage(StorageError::Corrupt(
                "a gap".into(),
            ))),
        ] {
            let NotRead::Refused(refusal) = not_told(&error) else {
                panic!("refused for good: {error:?}");
            };
            assert_eq!(refusal.code, event_error_code(&error));
        }
    }
}
