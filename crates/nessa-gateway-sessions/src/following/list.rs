use super::{
    list_place::{Places, Position, Reach},
    not_admitted,
    parts::in_parts,
    trying::Patience,
    FollowDoor, FollowListScope,
};
use async_trait::async_trait;
use futures_util::{future::select_all, FutureExt};
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_auth_ports::{
    application::{ports::Clock, session::AuthenticatedSession},
    domain::Owner,
};
use nessa_contract_sessions::shapes::{
    SessionLive, SessionRing, SessionRow, SessionsListFollowed, SessionsLive, SessionsShared,
};
use nessa_conversation::application::{
    Catalogue, CatalogueChangeWatch, CatalogueHead, CatalogueWatchState, ChangeCursor, ChangePage,
    ConversationCaller, ConversationError, ConversationService, ListChange, ListScope, Reader,
    WatchCatalogue, WatchRecords,
};
use nessa_conversation::asks_wire::{told_ask, wire_plan, wire_questions};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS;
use nessa_product_values::SharedRefusal;
use nessa_session_view::{domain::ConversationId, view::ConversationListEntry};
use nessa_view_timers::domain::Standing;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    future::pending,
    sync::Arc,
    time::Duration,
};
use tokio::sync::watch;

pub const LIST_GATHERS: Duration = Duration::from_millis(250);
const LOOKS_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);
const SHARED_RETRY: Duration = Duration::from_secs(5);
const READ_AT_ONCE: usize = 256;
const START_TRIES: usize = 3;
const MOST_WAKES_AT_ONCE: usize = 64;
const MOST_RINGS: usize = 16;

pub struct ConversationList {
    door: Arc<dyn FollowDoor>,
    service: Option<Arc<ConversationService>>,
    record_watches: Option<Arc<dyn WatchRecords>>,
    catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
    view_clock: Arc<dyn Clock>,
    follow_id: String,
    archived: bool,
    watched: Option<Watched>,
    owes_a_look: bool,
    left: HashSet<ConversationId>,
    places: Places,
    live: Vec<Live>,
    shared: Vec<Value>,
    shared_is_old: bool,
    patience: Patience,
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
    timers: Option<watch::Receiver<u64>>,
}

struct Reading<'a> {
    door: &'a dyn FollowDoor,
    service: &'a ConversationService,
    session: &'a AuthenticatedSession,
    who: ConversationCaller,
    scope: &'a FollowListScope,
    archived: bool,
}

struct Found {
    start: bool,
    told: Vec<(Vec<u64>, Told)>,
    end: Position,
}

enum Told {
    Row(Box<SessionRow>),
    Left(ConversationId),
}

impl ConversationList {
    pub fn new(
        door: Arc<dyn FollowDoor>,
        service: Option<Arc<ConversationService>>,
        record_watches: Option<Arc<dyn WatchRecords>>,
        catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
        view_clock: Arc<dyn Clock>,
        follow_id: &str,
        archived: bool,
    ) -> Self {
        Self {
            door,
            service,
            record_watches,
            catalogue_watches,
            view_clock,
            follow_id: follow_id.to_owned(),
            archived,
            watched: None,
            owes_a_look: false,
            left: HashSet::new(),
            places: Places::default(),
            live: Vec::new(),
            shared: Vec::new(),
            shared_is_old: true,
            patience: Patience::default(),
            sees_shared: false,
        }
    }

    fn watch(&mut self, owners: &[Owner]) -> Result<(), NotRead> {
        if let Some(watched) = &mut self.watched {
            if watched.owners != owners {
                watched.catalogues = catalogues(self.catalogue_watches.as_ref(), owners)?;
                watched.owners = owners.to_vec();
                self.owes_a_look = true;
            }
            return Ok(());
        }
        let records = self.record_watches.as_ref().ok_or_else(not_offered)?;
        self.watched = Some(Watched {
            catalogues: catalogues(self.catalogue_watches.as_ref(), owners)?,
            records: records.watch_any().map_err(|_| unavailable())?,
            shared: self.door.shared_chat_changes(),
            timers: self.service.as_ref().and_then(|service| {
                let timers = service.view_timers()?;
                Some(timers.changes())
            }),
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
                if let Ok(id) = ConversationId::new(&row.session_id) {
                    self.left.remove(&id);
                }
                true
            }
        });
    }

    fn tell_live(&mut self, chats: Vec<SessionLive>) {
        let now = self.view_clock.unix_milliseconds();
        let parts = in_parts(chats);
        let of = parts.len() as u64;
        let mut before = std::mem::take(&mut self.live).into_iter();
        let part = |(part, conversations)| {
            let mut live = SessionsLive {
                part: part as u64,
                of,
                server_now_ms: 0,
                sessions: conversations,
            };
            let doing = json(&live);
            let told = before.next().filter(|told| told.doing == doing);
            told.unwrap_or_else(|| {
                live.server_now_ms = now;
                Live {
                    doing,
                    told: json(&SessionsListFollowed {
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
    watches: Option<&Arc<dyn WatchCatalogue>>,
    owners: &[Owner],
) -> Result<Vec<CatalogueChangeWatch>, NotRead> {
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
        let timers = async {
            match &mut watched.timers {
                Some(timers) => timers.changed().await,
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
            state = timers => state.is_ok(),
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
        let service = self.service.clone().ok_or_else(not_offered)?;
        let door = self.door.clone();
        let scope = door.admit_list(session).await.map_err(not_admitted)?;
        let reading = Reading {
            door: door.as_ref(),
            service: &service,
            session,
            who: ConversationCaller::signed_in(session, self.follow_id.clone()),
            scope: &scope,
            archived: self.archived,
        };
        let catalogues = reading.catalogues().await?;
        let owners: Vec<_> = catalogues.iter().map(|one| one.owner.clone()).collect();
        self.watch(&owners)?;
        let reach = reading.reach(&catalogues, &owners).await?;
        let at = after.and_then(|place| self.places.read(&reach, owners.len(), place));
        let since = at.as_ref();
        let read = async {
            Ok((
                reading.found(&catalogues, since).await?,
                reading.live().await?,
            ))
        };
        let (mut found, live) = match read.await {
            Ok(read) => read,
            Err(error) => {
                return Err(self
                    .patience
                    .later(&error)
                    .unwrap_or_else(|| not_read(error)))
            }
        };
        self.patience.over();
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
    async fn catalogues(&self) -> Result<Vec<Catalogue>, NotRead> {
        let own = Owner::person(self.who.organization_id.clone(), self.scope.1.clone());
        self.service
            .catalogues_of(&self.who, &self.scope.0, own)
            .await
            .map_err(not_read)
    }

    async fn reach(&self, catalogues: &[Catalogue], owners: &[Owner]) -> Result<Reach, NotRead> {
        let policy = self.door.access_policy_built_from();
        let mut reader = vec![policy, self.who.principal_id.as_str().to_owned()];
        match &self.scope.0 {
            Reader::Owner => {
                reader.push("owner".to_owned());
                for part in catalogues.iter().filter(|one| one.only_of_app.is_some()) {
                    let subject = part.owner.subject();
                    reader.push(subject.kind().to_owned());
                    reader.push(subject.id().to_owned());
                }
            }
            Reader::OwnerPhone(phone) => {
                reader.push("phone".to_owned());
                reader.push(phone.receiver().receiver_id.clone());
            }
            Reader::PairedDevice { receiver_id } => {
                reader.push("paired".to_owned());
                reader.push(receiver_id.clone());
                let held = self
                    .door
                    .paired_grant_reach(receiver_id)
                    .await
                    .map_err(not_read)?
                    .ok_or_else(not_offered)?;
                for (conversation_id, capabilities, policy_revision) in held {
                    reader.push(conversation_id);
                    reader.push(capabilities);
                    reader.push(policy_revision.to_string());
                }
            }
        }
        let reader = reader.iter().map(String::as_str);
        Ok(Reach::new(owners, self.archived, reader))
    }

    fn scope(&self) -> ListScope<'_> {
        ListScope {
            reader: &self.scope.0,
            owner: &self.scope.1,
            policy: self.scope.2.as_deref(),
        }
    }

    async fn found(
        &self,
        catalogues: &[Catalogue],
        since: Option<&Position>,
    ) -> Result<Found, ConversationError> {
        if let Some(since) = since {
            if let Some(found) = self.walk(catalogues, Some(since)).await? {
                return Ok(found);
            }
        }
        for _ in 0..START_TRIES {
            if let Some(found) = self.walk(catalogues, None).await? {
                return Ok(found);
            }
        }
        Err(ConversationError::Unavailable)
    }

    async fn walk(
        &self,
        catalogues: &[Catalogue],
        since: Option<&Position>,
    ) -> Result<Option<Found>, ConversationError> {
        let mut incarnation = since.map(|since| since.incarnation.clone());
        let mut marks =
            since.map_or_else(|| vec![0; catalogues.len()], |since| since.marks.clone());
        let mut told = Vec::new();
        let mut unreadable = false;
        for (at, catalogue) in catalogues.iter().enumerate() {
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
                    .list_changes(
                        self.who.clone(),
                        self.archived,
                        &self.scope(),
                        catalogue,
                        page,
                    )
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

    async fn live(&self) -> Result<Vec<SessionLive>, ConversationError> {
        let mut rings = self.rings().await;
        let mut open = self.service.open_conversations().await;
        open.extend(rings.keys().filter_map(|id| ConversationId::new(id).ok()));
        open.sort_by_key(ToString::to_string);
        open.dedup();
        let (who, scope) = (self.who.clone(), self.scope());
        let listed = self.service.listed_rows(who, self.archived, &scope, &open);
        let mut live: Vec<_> = listed
            .await?
            .into_iter()
            .filter_map(|entry| {
                let rings = rings.remove(&entry.conversation_id);
                wire_live(entry, rings)
            })
            .collect();
        live.sort_by(|left, right| left.session_id.cmp(&right.session_id));
        Ok(live)
    }

    async fn rings(&self) -> HashMap<String, Vec<SessionRing>> {
        let mut rings: HashMap<String, Vec<SessionRing>> = HashMap::new();
        let Some(timers) = self.service.view_timers() else {
            return rings;
        };
        match timers.rings_up().await {
            Ok(kept) => {
                for kept in kept {
                    let Standing::Finished { due, .. } = kept.timer.standing() else {
                        continue;
                    };
                    let of_chat = rings.entry(kept.id.chat).or_default();
                    if of_chat.len() < MOST_RINGS {
                        of_chat.push(SessionRing {
                            view_id: kept.id.view,
                            label: kept.label,
                            due_at_ms: due,
                        });
                    }
                }
            }
            Err(problem) => tracing::warn!(?problem, "timers that rang could not be read"),
        }
        rings
    }

    async fn sees_shared(&self) -> Result<bool, NotRead> {
        Ok(matches!(self.scope.0, Reader::Owner)
            && self
                .door
                .sees_shared_catalogue(self.session)
                .await
                .map_err(not_read)?)
    }

    async fn shared(&self, shown: bool) -> Result<(Vec<Value>, bool), NotRead> {
        let (rows, complete) = if shown {
            self.door
                .list_shared(self.archived)
                .await
                .map_err(not_read)?
        } else {
            (Vec::new(), true)
        };
        let parts = in_parts(rows);
        let of = parts.len() as u64;
        let part = |(part, conversations)| {
            json(&SessionsListFollowed {
                shared: Some(SessionsShared {
                    part: part as u64,
                    of,
                    complete,
                    sessions: conversations,
                }),
                ..nothing()
            })
        };
        Ok((parts.into_iter().enumerate().map(part).collect(), complete))
    }
}

fn wire_row(entry: ConversationListEntry) -> SessionRow {
    SessionRow {
        session_id: entry.conversation_id,
        title: entry.title,
        preview: entry.preview,
        created_at_ms: entry.created_at_ms,
        updated_at_ms: entry.updated_at_ms,
        archived: entry.archived,
        project_id: entry.channel_id,
        ask: entry.ask.map(told_ask),
    }
}

fn wire_live(entry: ConversationListEntry, rings: Option<Vec<SessionRing>>) -> Option<SessionLive> {
    let live = SessionLive {
        session_id: entry.conversation_id,
        running: entry.running,
        running_since_ms: entry.running_since_ms,
        plan: entry.plan.map(wire_plan),
        questions: wire_questions(entry.questions),
        rings,
    };
    let tells =
        live.running || live.plan.is_some() || live.questions.is_some() || live.rings.is_some();
    tells.then_some(live)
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

fn first_rows(told: Vec<(Vec<u64>, Told)>) -> Vec<Row<Value>> {
    let rows: HashMap<_, _> = told
        .into_iter()
        .filter_map(|(_, told)| match told {
            Told::Row(row) => Some((row.session_id.clone(), *row)),
            Told::Left(_) => None,
        })
        .collect();
    let mut rows: Vec<_> = rows.into_values().collect();
    rows.sort_by(|left, right| {
        let newest = right.updated_at_ms.cmp(&left.updated_at_ms);
        newest.then_with(|| left.session_id.cmp(&right.session_id))
    });
    in_parts(rows)
        .into_iter()
        .filter(|rows| !rows.is_empty())
        .map(|rows| Row {
            change: json(&SessionsListFollowed {
                rows: Some(rows),
                ..nothing()
            }),
            place: None,
        })
        .collect()
}

fn change(told: Told) -> Value {
    json(&match told {
        Told::Row(row) => SessionsListFollowed {
            rows: Some(vec![*row]),
            ..nothing()
        },
        Told::Left(id) => SessionsListFollowed {
            removed: Some(id.to_string()),
            ..nothing()
        },
    })
}

fn json(told: &impl Serialize) -> Value {
    serde_json::to_value(told).expect("a change is JSON")
}

fn nothing() -> SessionsListFollowed {
    SessionsListFollowed {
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
