use super::locked::{digest_of, open, Bytes, Cover};
use super::ports::{Answer, KeyProblem, RoomLine, ServiceProblem, SharedDocPorts};
use super::room::{empty, Room};
use super::rooms::Rooms;
use super::signal::Cursor;
use crate::domain::{
    after_change_refusal, after_end, after_join_refusal, after_refusal, key_for_room, ChangeThen,
    Rest, Then,
};
use nessa_account_key::application::KeySecret;
use nessa_account_key::domain::new_id;
use nessa_cloud_contract::{
    ChangePart, Held, KeyRef, LiveContent, LiveHost, LiveLimits, LiveMessage, LiveMessageRequest,
    LivePage, LivePerson, LiveRefusal, Mode, PageRole, Person, Refusal, SavedContent,
};
use nessa_docs::application::{LiveEvents, LiveId, Outside, OutsidePresence};
use nessa_docs::domain::{Author, DocId, PersonId, WriterId};
use nessa_shared_docs_core::carry::{Next, Welcome};
use nessa_shared_docs_core::waits::join_wait_ms;
use nessa_timer::clock;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

pub(super) const ANSWER_WAIT: Duration = Duration::from_secs(30);
const MOST_KEYS_KEPT: usize = 8;
const MOST_STARTS_OVER: u32 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedDoc {
    pub page: String,
    pub doc: DocId,
    pub owner: Author,
    pub mode: Mode,
    pub was_public: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    Away,
    InStep,
    Behind,
    SignedOut,
    Resting(Rest),
}

pub(super) struct Desk {
    pub(super) live: LiveId,
    pub(super) events: LiveEvents,
    pub(super) has_news: bool,
}

pub(super) struct Stay {
    pub(super) room: String,
    pub(super) mode: Option<Mode>,
    pub(super) revision: u64,
    pub(super) key: Option<KeySecret>,
    pub(super) desk: Desk,
    pub(super) line: RoomLine,
    pub(super) me: String,
    pub(super) host: Option<LiveHost>,
    pub(super) limits: LiveLimits,
    pub(super) people: HashMap<String, Person>,
    pub(super) shown: HashMap<String, (PersonId, WriterId)>,
    pub(super) cursors: BTreeMap<WriterId, Cursor>,
    pub(super) cursors_at: Option<Instant>,
    pub(super) must_replace: bool,
    pub(super) go_on_at: Option<Instant>,
    pub(super) resent: u32,
}

pub(super) struct Carrier {
    pub(super) ports: SharedDocPorts,
    pub(super) shared: SharedDoc,
    pub(super) room: Option<Room>,
    pub(super) keys: Vec<KeySecret>,
    pub(super) replaced: usize,
    pub(super) replaced_at: Option<Instant>,
    started_over: u32,
    rooms: Arc<Rooms>,
}

pub(super) type Kept<T> = Result<T, Then>;

pub(super) fn outside_person(person: &Person) -> PersonId {
    match person {
        Person::Account { account } => PersonId::new(format!("nessa-account:{account}")),
        Person::Guest { guest } => PersonId::new(format!("nessa-guest:{guest}")),
    }
}

fn may_write(role: Option<PageRole>) -> bool {
    matches!(
        role,
        Some(PageRole::Owner | PageRole::Build | PageRole::Edit)
    )
}

impl From<ServiceProblem> for Then {
    fn from(problem: ServiceProblem) -> Self {
        match problem {
            ServiceProblem::Unavailable | ServiceProblem::Malformed => Self::AGAIN,
            ServiceProblem::SignInRequired => Self::SignIn,
            ServiceProblem::Refused(refusal) => after_refusal(&refusal),
        }
    }
}

impl From<KeyProblem> for Then {
    fn from(problem: KeyProblem) -> Self {
        match problem {
            KeyProblem::Later => Self::AGAIN,
            KeyProblem::PersonChanged | KeyProblem::Refused => Self::Rest(Rest::NotAllowed),
        }
    }
}

pub(super) fn is_not_found<T>(answer: &Answer<T>) -> bool {
    matches!(answer, Err(ServiceProblem::Refused(refusal)) if matches!(**refusal, Refusal::NotFound { .. }))
}

impl Stay {
    fn new(
        room: &str,
        mode: Option<Mode>,
        key: Option<KeySecret>,
        desk: Desk,
        line: RoomLine,
    ) -> Self {
        Self {
            room: room.to_owned(),
            mode,
            revision: 0,
            key,
            desk,
            line,
            me: String::new(),
            host: None,
            limits: LiveLimits {
                change_bytes: 0,
                signal_bytes: 0,
                signals_per_second: 0,
            },
            people: HashMap::new(),
            shown: HashMap::new(),
            cursors: BTreeMap::new(),
            cursors_at: None,
            must_replace: false,
            go_on_at: None,
            resent: 0,
        }
    }

    pub(super) async fn tell(&self, message: LiveMessageRequest) -> Kept<()> {
        self.line.send.send(message).await.map_err(|_| Then::AGAIN)
    }

    fn come(&mut self, person: LivePerson) {
        self.people.insert(person.connection, person.who);
    }

    fn is_me(&self, by: &Person) -> bool {
        self.people.get(&self.me) == Some(by)
    }
}

impl Carrier {
    pub(super) fn new(ports: SharedDocPorts, shared: SharedDoc, rooms: Arc<Rooms>) -> Self {
        Self {
            ports,
            shared,
            room: None,
            keys: Vec::new(),
            replaced: 0,
            replaced_at: None,
            started_over: 0,
            rooms,
        }
    }

    pub(super) fn left(&mut self) {
        if let Some(room) = &mut self.room {
            room.carry.lost();
        }
    }

    pub(super) fn request(&self) -> Kept<String> {
        new_id(&*self.ports.entropy, "request_").map_err(|_| Then::AGAIN)
    }

    pub(super) fn wait_ms(&self, failures: u32) -> u64 {
        let mut draw = [0; 4];
        let _unlucky = self.ports.entropy.fill(&mut draw);
        join_wait_ms(failures, u32::from_be_bytes(draw))
    }

    pub(super) fn room(&mut self) -> Kept<&mut Room> {
        self.room.as_mut().ok_or(Then::AGAIN)
    }

    pub(super) fn enter(&mut self, id: &str) -> Kept<&mut Room> {
        if self.room.as_ref().is_none_or(|room| room.id != id) {
            self.room = Room::new(id.to_owned(), &*self.ports.merge);
        }
        self.room()
    }

    pub(super) async fn secret(&mut self, key: &KeyRef) -> Kept<KeySecret> {
        if let Some(known) = self.keys.iter().find(|known| known.key == *key) {
            return Ok(known.clone());
        }
        let opened = self.ports.keys.open(key).await?;
        if self.keys.len() >= MOST_KEYS_KEPT {
            self.keys.remove(0);
        }
        self.keys.push(opened.clone());
        Ok(opened)
    }

    pub(super) async fn room_key(
        &mut self,
        room: &str,
        key: Option<&KeyRef>,
    ) -> Kept<Option<KeySecret>> {
        match (key, self.shared.mode) {
            (None, Mode::Public) => Ok(None),
            (Some(key), Mode::Private) if key.key == key_for_room(room) => {
                self.secret(key).await.map(Some)
            }
            _ => Err(Then::Rest(Rest::NotAllowed)),
        }
    }

    pub(super) async fn turn(
        &mut self,
        settled: &mut Vec<oneshot::Sender<Result<(), Then>>>,
        status: &watch::Sender<Carried>,
    ) -> Then {
        let ready = self.settled_page().await;
        let answer = ready.as_ref().map(|_| ()).map_err(|then| *then);
        for asker in settled.drain(..) {
            let _gone = asker.send(answer);
        }
        let (page, desk) = match ready {
            Ok(ready) => ready,
            Err(then) => return then,
        };
        self.rooms.entered(&page.page, &page.room);
        if !page.together {
            return Then::Rest(Rest::Stopped);
        }
        self.stay(page, desk, status)
            .await
            .err()
            .unwrap_or(Then::AGAIN)
    }

    async fn settled_page(&mut self) -> Kept<(LivePage, Desk)> {
        let page = self.ports.live.page(&self.shared.page).await?;
        if page.role != Some(PageRole::Owner) || page.mode != self.shared.mode {
            return Err(Then::Rest(Rest::NotAllowed));
        }
        let desk = self.sit().await?;
        self.settle(page, desk).await
    }

    pub(super) async fn join(
        &mut self,
        id: &str,
        mode: Option<Mode>,
        key: Option<KeySecret>,
        desk: Desk,
    ) -> Kept<Stay> {
        let line = self.ports.live.connect(id).await?;
        let held = self.enter(id)?.carry.place().map(|place| Held {
            room: id.to_owned(),
            generation: place.generation,
            order: place.order,
        });
        let stay = Stay::new(id, mode, key, desk, line);
        stay.tell(LiveMessageRequest::Join {
            held,
            release: None,
            guest_name: None,
            agent: None,
        })
        .await?;
        Ok(stay)
    }

    async fn stay(
        &mut self,
        page: LivePage,
        desk: Desk,
        status: &watch::Sender<Carried>,
    ) -> Kept<()> {
        let key = self.room_key(&page.room, page.key.as_ref()).await?;
        let mode = Some(self.shared.mode);
        let mut stay = self.join(&page.room, mode, key, desk).await?;
        let first = clock::timeout(ANSWER_WAIT, stay.line.receive.recv()).await;
        self.hear(&mut stay, first.ok().flatten()).await?;
        loop {
            self.pump(&mut stay).await?;
            let in_step = self.room()?.carry.may_make() && !stay.desk.has_news;
            status.send_replace(if in_step {
                Carried::InStep
            } else {
                Carried::Behind
            });
            tokio::select! {
                message = stay.line.receive.recv() => self.hear(&mut stay, message).await?,
                event = stay.desk.events.next() => self.local(&mut stay, event).await?,
                () = until(stay.go_on_at) => stay.go_on_at = None,
                () = until(stay.cursors_at) => self.show_cursors(&mut stay),
            }
        }
    }

    pub(super) async fn hear(&mut self, stay: &mut Stay, message: Option<LiveMessage>) -> Kept<()> {
        match message.ok_or(Then::AGAIN)? {
            LiveMessage::Joined {
                you,
                page,
                saved,
                start_over,
                after,
                head,
                people,
                host,
                limits,
                ..
            } => {
                if page.room != stay.room || stay.mode.is_some_and(|mode| mode != page.mode) {
                    return Err(Then::ReadPage);
                }
                if stay.mode.is_some() && !may_write(page.live_role) {
                    return Err(Then::Rest(Rest::NotAllowed));
                }
                if page.mode == Mode::Public && !self.shared.was_public {
                    return Err(Then::Rest(Rest::NotAllowed));
                }
                stay.me = you;
                stay.host = host;
                stay.limits = limits;
                people.into_iter().for_each(|person| stay.come(person));
                let welcome = Welcome {
                    generation: page.generation,
                    start_over,
                    saved: saved.as_ref().map(|saved| saved.through),
                    after,
                    head,
                };
                stay.mode = Some(page.mode);
                stay.revision = page.revision;
                self.welcome(stay, welcome, saved).await
            }
            LiveMessage::Change {
                order,
                request_id,
                by,
                part,
                content,
                ..
            } => {
                if self.room()?.is_ours(&request_id) && stay.is_me(&by) {
                    return self.ours_came(stay, order);
                }
                match self.room()?.carry.next(order) {
                    Next::Known => Ok(()),
                    Next::Gap => Err(Then::AGAIN),
                    Next::Deal => {
                        let cover = (request_id.as_str(), part);
                        let fits = self.take_change(stay, &by, cover, &content).await?;
                        if !fits {
                            tracing::warn!(
                                page = %self.shared.page,
                                room = %stay.room,
                                person = %outside_person(&by),
                                order,
                                request = %request_id,
                                "a change from outside was left out of the document"
                            );
                        }
                        Ok(())
                    }
                }
            }
            LiveMessage::Placed {
                request_id, order, ..
            } => {
                if !self.room()?.is_ours(&request_id) {
                    return Err(Then::AGAIN);
                }
                self.ours_came(stay, order)
            }
            LiveMessage::Refused {
                request_id: None,
                error,
            } => Err(after_join_refusal(&error)),
            LiveMessage::Refused {
                request_id: Some(request),
                error,
            } => self.refused(stay, &request, &error),
            LiveMessage::Signal { from, content } => self.show(stay, from, &content).await,
            LiveMessage::PersonHere { person } => {
                let can_go_on = person.connection != stay.me || may_write(Some(person.role));
                stay.come(person);
                if can_go_on {
                    Ok(())
                } else {
                    Err(Then::ReadPage)
                }
            }
            LiveMessage::PersonGone { connection } => {
                stay.people.remove(&connection);
                self.hide(stay, &connection).await
            }
            LiveMessage::Host { host } => {
                stay.host = host;
                Ok(())
            }
            LiveMessage::RoomKey { key } => {
                stay.key = self.room_key(&stay.room, Some(&key)).await?;
                Ok(())
            }
            LiveMessage::SaveWanted => self.save(stay).await,
            LiveMessage::Saved { .. } => Ok(()),
            LiveMessage::Ended { reason } => Err(after_end(reason)),
        }
    }

    async fn welcome(
        &mut self,
        stay: &mut Stay,
        welcome: Welcome,
        saved: Option<SavedContent>,
    ) -> Kept<()> {
        let merge = self.ports.merge.clone();
        let fresh = || empty(&*merge).ok_or(Then::AGAIN);
        let room = self.room()?;
        let Ok(joined) = room.carry.joined(welcome) else {
            tracing::warn!(room = %room.id, "the live service's welcome does not add up");
            self.room = None;
            return Err(Then::AGAIN);
        };
        if joined.start_over {
            room.ours = None;
            room.mirror = fresh()?;
        }
        let Some(saved) = saved else {
            return Ok(());
        };
        let plain = self.read_saved(stay, &saved).await?;
        let mut mirror = fresh()?;
        let page = PersonId::new(format!("nessa-page:{}", self.shared.page));
        let fits = match plain {
            Some(plain) => {
                self.carry_in(&mut stay.desk, &Outside::Several(page), &plain)
                    .await?
                    && mirror.merge(&plain).is_ok()
            }
            None => false,
        };
        let room = self.room()?;
        room.mirror = mirror;
        room.carry.loaded(fits);
        Ok(())
    }

    async fn read_saved(&mut self, stay: &Stay, saved: &SavedContent) -> Kept<Option<Bytes>> {
        let stored = self.ports.live.read(&stay.room, &saved.content).await;
        if is_not_found(&stored) {
            return Err(Then::AGAIN);
        }
        let stored = stored?;
        if digest_of(&stored) != saved.content.digest {
            return Err(Then::AGAIN);
        }
        let key = match (&saved.key, stay.mode) {
            (Some(key), Some(Mode::Private)) => Some(self.secret(key).await?),
            (None, Some(Mode::Public)) => None,
            _ => return Ok(None),
        };
        let cover = Cover::Saved {
            room: &stay.room,
            request: &saved.request_id,
        };
        Ok(cover.open_bytes(key.as_ref(), &stored).ok())
    }

    async fn take_change(
        &mut self,
        stay: &mut Stay,
        by: &Person,
        (request, part): (&str, ChangePart),
        content: &LiveContent,
    ) -> Kept<bool> {
        if part != ChangePart::Content {
            self.room()?.carry.dealt(true);
            return Ok(true);
        }
        let cover = Cover::Change {
            room: &stay.room.clone(),
            request,
            part,
        };
        let plain = self.open(stay.mode, content, cover).await?;
        let by = Outside::Person(outside_person(by));
        let fits = match &plain {
            Some(plain) => self.carry_in(&mut stay.desk, &by, plain).await?,
            None => false,
        };
        let change = plain.as_ref().filter(|_| fits);
        Ok(self.room()?.take(change.map(|change| change.as_slice())))
    }

    async fn open(
        &mut self,
        mode: Option<Mode>,
        content: &LiveContent,
        cover: Cover<'_>,
    ) -> Kept<Option<Bytes>> {
        let key = match (content, mode) {
            (LiveContent::Open { .. }, Some(Mode::Public)) => None,
            (LiveContent::Locked { key, .. }, Some(Mode::Private)) => Some(self.secret(key).await?),
            _ => return Ok(None),
        };
        Ok(open(|_| key.clone(), cover, content).ok())
    }

    fn ours_came(&mut self, stay: &mut Stay, order: u64) -> Kept<()> {
        self.started_over = 0;
        stay.resent = 0;
        let room = self.room()?;
        match room.carry.next(order) {
            Next::Deal => room.take_ours(),
            Next::Known => room.forget_ours(),
            Next::Gap => return Err(Then::AGAIN),
        }
        stay.desk.has_news = true;
        Ok(())
    }

    fn refused(&mut self, stay: &mut Stay, request: &str, error: &LiveRefusal) -> Kept<()> {
        if !self.room()?.is_ours(request) {
            return Ok(());
        }
        match after_change_refusal(error) {
            ChangeThen::SendAgain { after_seconds } => {
                let wait = match after_seconds {
                    Some(seconds) => Duration::from_secs(u64::from(seconds)),
                    None => Duration::from_millis(self.wait_ms(stay.resent)),
                };
                stay.resent += 1;
                stay.go_on_at = Some(clock::now() + wait);
                self.room()?.carry.not_placed();
                Ok(())
            }
            ChangeThen::NewKey => Err(Then::ReadPage),
            ChangeThen::ReplaceContent => {
                stay.must_replace = true;
                self.room()?.forget_ours();
                Ok(())
            }
            ChangeThen::StartOver => {
                self.room = None;
                self.started_over += 1;
                Err(if self.started_over > MOST_STARTS_OVER {
                    Then::Rest(Rest::Refused)
                } else {
                    Then::AGAIN
                })
            }
            ChangeThen::Leave(then) => Err(then),
        }
    }

    async fn show(&mut self, stay: &mut Stay, from: String, content: &LiveContent) -> Kept<()> {
        let Some(who) = stay.people.get(&from).map(outside_person) else {
            return Ok(());
        };
        let cover = Cover::Signal {
            room: &stay.room.clone(),
            connection: &from,
        };
        let Some(cursor) = self.open(stay.mode, content, cover).await? else {
            return Ok(());
        };
        let Some(Cursor { writer, at, .. }) = Cursor::read(&cursor) else {
            return Ok(());
        };
        if stay
            .shown
            .get(&from)
            .is_some_and(|(_, before)| *before != writer)
        {
            self.hide(stay, &from).await?;
        }
        let shown = OutsidePresence {
            person: who.clone(),
            writer,
            data: at,
        };
        if self
            .ports
            .docs
            .show_outside(&stay.desk.live, shown)
            .await
            .is_ok()
        {
            stay.shown.insert(from, (who, writer));
        }
        Ok(())
    }

    async fn hide(&mut self, stay: &mut Stay, connection: &str) -> Kept<()> {
        if let Some((person, writer)) = stay.shown.remove(connection) {
            let gone = OutsidePresence {
                person,
                writer,
                data: None,
            };
            let _left = self.ports.docs.show_outside(&stay.desk.live, gone).await;
        }
        Ok(())
    }
}

pub(super) async fn until(at: Option<Instant>) {
    match at {
        Some(at) => clock::sleep_until(at).await,
        None => std::future::pending().await,
    }
}
