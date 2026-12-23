use super::{
    access::{not_admitted, request_turn},
    list_place::{Places, Position, Reach},
    parts::in_parts,
};
use crate::conversation::application::{
    CatalogueChangeWatch, CatalogueHead, CatalogueWatchState, ChangeCursor, ChangePage,
    ConversationCaller, ConversationError, ConversationService, ListChange, ListScope, Reader,
};
use crate::product::{
    conversation::{caller, wire_live, wire_row},
    read_access::{admit_index_rows, admit_list, CatalogueReader},
    shared_chat,
    state::ProductRouteState,
    subscription::retry_after,
};
use async_trait::async_trait;
use futures_util::{future::select_all, FutureExt};
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_auth::{application::session::AuthenticatedSession, domain::Owner};
use nessa_contract_sessions::shapes::{
    ConversationListFollowed, ConversationLive, ConversationRow, ConversationsLive,
    ConversationsShared,
};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::SharedRefusal;
use nessa_session_view::{domain::ConversationId, view::ConversationListEntry};
use nessa_timer::clock;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    future::{pending, Future},
    time::Duration,
};
use tokio::sync::watch;

pub const LIST_GATHERS: Duration = Duration::from_millis(250);
const LOOKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);
const SHARED_RETRY: Duration = Duration::from_secs(5);
const READ_AT_ONCE: usize = 256;
const START_TRIES: usize = 3;
const MOST_WAKES_AT_ONCE: usize = 64;

pub(in crate::product) struct ConversationList {
    state: ProductRouteState,
    follow_id: String,
    archived: bool,
    watched: Option<Watched>,
    owes_a_look: bool,
    left: HashSet<ConversationId>,
    places: Places,
    live: Vec<Live>,
    shared: Vec<Value>,
    shared_is_old: bool,
    sees_shared: bool,
}

struct Live {
    doing: Value,
    told: Value,
}

struct Watched {
    owners: Vec<Owner>,
    catalogues: Vec<CatalogueChangeWatch>,
    records: CommittedChangeWatch,
    shared: Option<watch::Receiver<u64>>,
}

struct Reading<'a> {
    state: &'a ProductRouteState,
    service: &'a ConversationService,
    session: &'a AuthenticatedSession,
    who: ConversationCaller,
    scope: &'a CatalogueReader,
    archived: bool,
}

struct Found {
    start: bool,
    told: Vec<(Vec<u64>, Told)>,
    end: Position,
}

enum Told {
    Row(Box<ConversationRow>),
    Left(ConversationId),
}

impl ConversationList {
    pub(in crate::product) fn new(
        state: &ProductRouteState,
        follow_id: &str,
        archived: bool,
    ) -> Self {
        Self {
            state: state.clone(),
            follow_id: follow_id.to_owned(),
            archived,
            watched: None,
            owes_a_look: false,
            left: HashSet::new(),
            places: Places::default(),
            live: Vec::new(),
            shared: Vec::new(),
            shared_is_old: true,
            sees_shared: false,
        }
    }

    fn watch(&mut self, owners: &[Owner]) -> Result<(), NotRead> {
        if let Some(watched) = &mut self.watched {
            if watched.owners != owners {
                watched.catalogues = catalogues(&self.state, owners)?;
                watched.owners = owners.to_vec();
                self.owes_a_look = true;
            }
            return Ok(());
        }
        let records = self.state.reads.record_watches.as_ref();
        let records = records.ok_or_else(not_offered)?;
        self.watched = Some(Watched {
            catalogues: catalogues(&self.state, owners)?,
            records: records.watch_any().map_err(|_| unavailable())?,
            shared: self
                .state
                .linking
                .peers
                .as_ref()
                .map(|peers| peers.shared_chat_changes()),
            owners: owners.to_vec(),
        });
        self.owes_a_look = true;
        Ok(())
    }

    fn take_waiting_wakes(&mut self) {
        for _ in 0..MOST_WAKES_AT_ONCE {
            if self.changed().now_or_never() != Some(Woken::Changed) {
                return;
            }
        }
    }

    fn tell_who_left_once(&mut self, told: &mut Vec<(Vec<u64>, Told)>) {
        told.retain(|(_, told)| match told {
            Told::Left(id) => self.left.insert(id.clone()),
            Told::Row(row) => {
                if let Ok(id) = ConversationId::new(&row.conversation_id) {
                    self.left.remove(&id);
                }
                true
            }
        });
    }

    fn tell_live(&mut self, chats: Vec<ConversationLive>) {
        let now = self.state.view_clock.unix_milliseconds();
        let parts = in_parts(chats);
        let of = parts.len() as u64;
        let mut before = std::mem::take(&mut self.live).into_iter();
        let part = |(part, conversations)| {
            let mut live = ConversationsLive {
                part: part as u64,
                of,
                server_now_ms: 0,
                conversations,
            };
            let doing = json(&live);
            let told = before.next().filter(|told| told.doing == doing);
            told.unwrap_or_else(|| {
                live.server_now_ms = now;
                Live {
                    doing,
                    told: json(&ConversationListFollowed {
                        live: Some(live),
                        ..nothing()
                    }),
                }
            })
        };
        self.live = parts.into_iter().enumerate().map(part).collect();
    }
}

fn catalogues(
    state: &ProductRouteState,
    owners: &[Owner],
) -> Result<Vec<CatalogueChangeWatch>, NotRead> {
    let watches = state.reads.catalogue_watches.as_ref();
    let watches = watches.ok_or_else(not_offered)?;
    Ok(owners.iter().map(|owner| watches.watch(owner)).collect())
}

#[async_trait]
impl Followed for ConversationList {
    type Caller = AuthenticatedSession;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        let Some(watched) = &mut self.watched else {
            return Woken::Closed;
        };
        if std::mem::take(&mut self.owes_a_look) {
            return Woken::Changed;
        }
        let catalogues = watched.catalogues.iter_mut();
        let catalogue = select_all(catalogues.map(|one| Box::pin(one.changed())));
        let shared = async {
            match &mut watched.shared {
                Some(shared) => shared.changed().await,
                None => pending().await,
            }
        };
        let goes_on = tokio::select! {
            state = watched.records.changed() => matches!(state, ChangeWatchState::Dirty),
            (state, ..) = catalogue => matches!(state, CatalogueWatchState::Dirty),
            state = shared => {
                self.shared_is_old = true;
                state.is_ok()
            }
        };
        if goes_on {
            Woken::Changed
        } else {
            Woken::Closed
        }
    }

    async fn read(
        &mut self,
        session: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        self.take_waiting_wakes();
        let state = self.state.clone();
        let service = state.conversation.service.clone();
        let service = service.ok_or_else(not_offered)?;
        let _turn = request_turn(&state).await?;
        let scope = admit_list(&state, session).await.map_err(not_admitted)?;
        let reading = Reading {
            state: &state,
            service: &service,
            session,
            who: caller(session, self.follow_id.clone()),
            scope: &scope,
            archived: self.archived,
        };
        let owners = reading.owners()?;
        self.watch(&owners)?;
        let reach = reading.reach(&owners).await?;
        let at = after.and_then(|place| self.places.read(&reach, owners.len(), place));
        let since = at.as_ref();
        let mut found = patiently(|| reading.found(&owners, since)).await?;
        let live = patiently(|| reading.live()).await?;
        let mut ids = row_ids(&found.told);
        ids.extend(live.iter().map(|chat| chat.conversation_id.clone()));
        admit_index_rows(&state, session, ids.iter().map(String::as_str))
            .await
            .map_err(not_read)?;
        if found.start {
            self.live.clear();
            self.left.clear();
        }
        self.tell_who_left_once(&mut found.told);
        let sees_shared = reading.sees_shared().await?;
        if self.shared_is_old || sees_shared != self.sees_shared {
            let (shared, complete) = reading.shared(sees_shared).await?;
            self.sees_shared = sees_shared;
            self.shared = shared;
            self.shared_is_old = !complete;
        }
        let incarnation = found.end.incarnation.clone();
        let place = self.places.give(&reach, found.end);
        let changes = if found.start {
            first_rows(found.told)
        } else {
            let places = &mut self.places;
            let row = |(marks, told)| {
                let at = Position {
                    incarnation: incarnation.clone(),
                    marks,
                };
                Row {
                    change: change(told),
                    place: Some(places.on_the_way(&reach, &at)),
                }
            };
            found.told.into_iter().map(row).collect()
        };
        self.tell_live(live);
        let facts = self.live.iter().map(|live| &live.told).chain(&self.shared);
        Ok(Read {
            start: found.start,
            changes,
            then: Then::Rest {
                place: Some(place),
                facts: facts.cloned().collect(),
                look_again: Some(if self.shared_is_old {
                    SHARED_RETRY
                } else {
                    LOOKS_AGAIN
                }),
            },
        })
    }

    fn gathers(&self) -> Duration {
        LIST_GATHERS
    }
}

impl Reading<'_> {
    fn owners(&self) -> Result<Vec<Owner>, NotRead> {
        let own = Owner::person(self.who.organization_id.clone(), self.scope.owner.clone());
        let mut owners = match self.scope.reader {
            Reader::Owner => self
                .service
                .reached_catalogues(&self.who, own)
                .map_err(not_read)?,
            _ => vec![own],
        };
        owners.sort_by_cached_key(|owner| {
            let subject = owner.subject();
            (subject.kind(), subject.id().to_owned())
        });
        owners.dedup();
        Ok(owners)
    }

    async fn reach(&self, owners: &[Owner]) -> Result<Reach, NotRead> {
        let policy = self.state.reads.conversation_access.as_ref();
        let policy = policy.map_or("", |policy| policy.built_from());
        let mut reader = vec![policy.to_owned(), self.who.principal_id.as_str().to_owned()];
        match &self.scope.reader {
            Reader::Owner => reader.push("owner".to_owned()),
            Reader::OwnerPhone(phone) => {
                reader.push("phone".to_owned());
                reader.push(phone.receiver().receiver_id.clone());
            }
            Reader::PairedDevice { receiver_id } => {
                reader.push("paired".to_owned());
                reader.push(receiver_id.clone());
                let reads = self.state.reads.passive_read.as_ref();
                let (_, _, grants) = reads.ok_or_else(not_offered)?;
                let held = grants.grant_log_since(receiver_id, None);
                for grant in held.await.map_err(not_read)?.entries {
                    let Some(held) = grant.held else { continue };
                    reader.push(grant.conversation_id);
                    reader.push(held.capabilities);
                    reader.push(held.policy_revision.to_string());
                }
            }
        }
        let reader = reader.iter().map(String::as_str);
        Ok(Reach::new(owners, self.archived, reader))
    }

    fn scope(&self) -> ListScope<'_> {
        ListScope {
            reader: &self.scope.reader,
            owner: &self.scope.owner,
            policy: self.scope.policy.as_deref(),
        }
    }

    async fn found(
        &self,
        owners: &[Owner],
        since: Option<&Position>,
    ) -> Result<Found, ConversationError> {
        if let Some(since) = since {
            if let Some(found) = self.walk(owners, Some(since)).await? {
                return Ok(found);
            }
        }
        for _ in 0..START_TRIES {
            if let Some(found) = self.walk(owners, None).await? {
                return Ok(found);
            }
        }
        Err(ConversationError::Unavailable)
    }

    async fn walk(
        &self,
        owners: &[Owner],
        since: Option<&Position>,
    ) -> Result<Option<Found>, ConversationError> {
        let mut incarnation = since.map(|since| since.incarnation.clone());
        let mut marks = since.map_or_else(|| vec![0; owners.len()], |since| since.marks.clone());
        let mut told = Vec::new();
        let mut unreadable = false;
        for (at, owner) in owners.iter().enumerate() {
            let from = marks[at];
            let mut changes = Vec::new();
            let mut after: Option<ChangeCursor> = None;
            loop {
                let page = ChangePage {
                    since: from,
                    after: after.take(),
                    limit: READ_AT_ONCE,
                };
                let page = self
                    .service
                    .list_changes(self.who.clone(), self.archived, &self.scope(), owner, page)
                    .await?;
                let CatalogueHead {
                    incarnation: store,
                    revision,
                } = page.head;
                if *incarnation.get_or_insert_with(|| store.clone()) != store || revision < from {
                    return Ok(None);
                }
                unreadable |= page.unreadable;
                changes.extend(page.rows);
                match page.next {
                    Some(next) => after = Some(next),
                    None => {
                        marks[at] = revision;
                        break;
                    }
                }
            }
            for (cursor, change) in changes {
                let change = match change {
                    ListChange::Listed(entry) => Told::Row(Box::new(wire_row(*entry))),
                    ListChange::Removed(_) if since.is_none() => continue,
                    ListChange::Removed(id) => Told::Left(
                        ConversationId::new(&id).map_err(|_| ConversationError::Metadata)?,
                    ),
                };
                let mut marks = marks.clone();
                marks[at] = cursor.revision;
                told.push((marks, change));
            }
        }
        if unreadable {
            tracing::warn!("stored conversations were left out of the list: they can't be read");
        }
        if since.is_some() {
            self.keep_what_moved_here(&mut told).await?;
        }
        Ok(Some(Found {
            start: since.is_none(),
            told,
            end: Position {
                incarnation: incarnation.ok_or(ConversationError::Unavailable)?,
                marks,
            },
        }))
    }

    async fn keep_what_moved_here(
        &self,
        told: &mut [(Vec<u64>, Told)],
    ) -> Result<(), ConversationError> {
        let left: Vec<_> = told
            .iter()
            .filter_map(|(_, told)| match told {
                Told::Left(id) => Some(id.clone()),
                Told::Row(_) => None,
            })
            .collect();
        if left.is_empty() {
            return Ok(());
        }
        let (who, scope) = (self.who.clone(), self.scope());
        let listed = self
            .service
            .listed_rows(who, self.archived, &scope, &left)
            .await?;
        say_where_they_are_now(told, listed);
        Ok(())
    }

    async fn live(&self) -> Result<Vec<ConversationLive>, ConversationError> {
        let mut open = self.service.open_conversations().await;
        open.sort_by_key(ToString::to_string);
        let (who, scope) = (self.who.clone(), self.scope());
        let listed = self.service.listed_rows(who, self.archived, &scope, &open);
        let mut live: Vec<_> = listed.await?.into_iter().filter_map(wire_live).collect();
        live.sort_by(|left, right| left.conversation_id.cmp(&right.conversation_id));
        Ok(live)
    }

    async fn sees_shared(&self) -> Result<bool, NotRead> {
        Ok(matches!(self.scope.reader, Reader::Owner)
            && shared_chat::catalogue_admitted(self.state, self.session, true)
                .await
                .map_err(not_read)?)
    }

    async fn shared(&self, shown: bool) -> Result<(Vec<Value>, bool), NotRead> {
        let state = self.state;
        let source = shown.then(|| shared_chat::source(state)).flatten();
        let (rows, complete) = match source {
            None => (Vec::new(), true),
            Some(source) => match source.list(self.archived).await {
                Ok(catalogue) => {
                    let local = shared_chat::local_ids(state, &catalogue.rows)
                        .await
                        .map_err(not_read)?;
                    let rows = shared_chat::omit_local(catalogue.rows, &local);
                    (rows, catalogue.complete)
                }
                Err(error) => {
                    tracing::warn!(%error, "shared conversations could not be read for the list");
                    (Vec::new(), false)
                }
            },
        };
        let parts = in_parts(rows);
        let of = parts.len() as u64;
        let part = |(part, conversations)| {
            json(&ConversationListFollowed {
                shared: Some(ConversationsShared {
                    part: part as u64,
                    of,
                    complete,
                    conversations,
                }),
                ..nothing()
            })
        };
        Ok((parts.into_iter().enumerate().map(part).collect(), complete))
    }
}

fn say_where_they_are_now(told: &mut [(Vec<u64>, Told)], listed: Vec<ConversationListEntry>) {
    let listed: HashMap<_, _> = listed
        .into_iter()
        .map(|entry| (entry.conversation_id.clone(), entry))
        .collect();
    for (_, told) in told {
        if let Told::Left(id) = told {
            if let Some(entry) = listed.get(&id.to_string()) {
                *told = Told::Row(Box::new(wire_row(entry.clone())));
            }
        }
    }
}

fn row_ids(told: &[(Vec<u64>, Told)]) -> Vec<String> {
    told.iter()
        .filter_map(|(_, told)| match told {
            Told::Row(row) => Some(row.conversation_id.clone()),
            Told::Left(_) => None,
        })
        .collect()
}

fn first_rows(told: Vec<(Vec<u64>, Told)>) -> Vec<Row<Value>> {
    let rows: HashMap<_, _> = told
        .into_iter()
        .filter_map(|(_, told)| match told {
            Told::Row(row) => Some((row.conversation_id.clone(), *row)),
            Told::Left(_) => None,
        })
        .collect();
    let mut rows: Vec<_> = rows.into_values().collect();
    rows.sort_by(|left, right| {
        let newest = right.updated_at_ms.cmp(&left.updated_at_ms);
        newest.then_with(|| left.conversation_id.cmp(&right.conversation_id))
    });
    in_parts(rows)
        .into_iter()
        .filter(|rows| !rows.is_empty())
        .map(|rows| Row {
            change: json(&ConversationListFollowed {
                rows: Some(rows),
                ..nothing()
            }),
            place: None,
        })
        .collect()
}

fn change(told: Told) -> Value {
    json(&match told {
        Told::Row(row) => ConversationListFollowed {
            rows: Some(vec![*row]),
            ..nothing()
        },
        Told::Left(id) => ConversationListFollowed {
            removed: Some(id.to_string()),
            ..nothing()
        },
    })
}

fn json(told: &impl Serialize) -> Value {
    serde_json::to_value(told).expect("a change is JSON")
}

async fn patiently<T, F>(read: impl Fn() -> F) -> Result<T, NotRead>
where
    F: Future<Output = Result<T, ConversationError>>,
{
    let mut tries = 0;
    loop {
        let error = match read().await {
            Ok(found) => return Ok(found),
            Err(error) => error,
        };
        let Some(wait) = retry_after(&error, tries) else {
            return Err(not_read(error));
        };
        tries += 1;
        clock::sleep(wait).await;
    }
}

fn nothing() -> ConversationListFollowed {
    ConversationListFollowed {
        rows: None,
        removed: None,
        live: None,
        shared: None,
    }
}

fn unavailable() -> NotRead {
    NotRead::Again(Some(SharedRefusal::Unavailable.into()))
}

fn not_offered() -> NotRead {
    NotRead::Refused(SharedRefusal::NotSupported.into())
}

fn not_read(error: ConversationError) -> NotRead {
    tracing::debug!(%error, "the conversation list could not be read");
    unavailable()
}
