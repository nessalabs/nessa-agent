use super::locked::Cover;
use super::page_side::{Kept, PageSide};
use super::ports::{RoomLine, SharedDocPorts};
use super::rooms::Rooms;
use super::signal::Cursor;
use crate::domain::{
    after_change_refusal, after_end, after_join_refusal, ChangeThen, PageLock, Rest, Then,
};
use nessa_account_key::application::KeySecret;
use nessa_cloud_contract::{
    ChangePart, Held, LiveContent, LiveHost, LiveLimits, LiveMessage, LiveMessageRequest, LivePage,
    LivePerson, LiveRefusal, Mode, Person, SavedContent,
};
use nessa_cloud_sealing::Entropy;
use nessa_docs::application::{LiveEvents, LiveId, Outside, OutsidePresence, RoomCarry};
use nessa_docs::domain::{Caller, DocId, PersonId, WriterId};
use nessa_shared_docs_core::waits::join_wait_ms;
use nessa_sync::shared_log::application::{CarryProblem, Content, TurnedDown};
use nessa_sync::shared_log::domain::{Id, Next, Start, Welcome};
use nessa_timer::clock;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

pub(super) const ANSWER_WAIT: Duration = Duration::from_secs(30);
const MOST_STARTS_OVER: u32 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedDoc {
    pub page: String,
    pub doc: DocId,
    pub owner: Caller,
    pub lock: PageLock,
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

pub(super) struct Room {
    id: String,
    pub(super) carry: RoomCarry,
}

impl Room {
    fn ours(&self, request: &str) -> Option<Id> {
        Id::new(request).ok().filter(|id| self.carry.is_ours(id))
    }
}

pub(super) struct Desk {
    pub(super) live: LiveId,
    pub(super) events: LiveEvents,
    pub(super) has_news: bool,
}

pub(super) struct Saving {
    pub(super) as_host: u64,
    pub(super) save: Pin<Box<dyn Future<Output = Kept<LiveMessageRequest>> + Send>>,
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
    pub(super) go_on_at: Option<Instant>,
    pub(super) resent: u32,
    pub(super) saving: Option<Saving>,
}

pub(super) struct Carrier {
    pub(super) ports: SharedDocPorts,
    pub(super) shared: SharedDoc,
    pub(super) room: Option<Room>,
    pub(super) side: PageSide,
    pub(super) replaced: usize,
    pub(super) replaced_at: Option<Instant>,
    started_over: u32,
    rooms: Arc<Rooms>,
}

const GUEST: &str = "nessa-guest:";

pub(super) fn outside_person(person: &Person) -> PersonId {
    match person {
        Person::Account { account } => PersonId::new(format!("nessa-account:{account}")),
        Person::Guest { guest } => PersonId::new(format!("{GUEST}{guest}")),
    }
}

pub fn is_guest(person: &PersonId) -> bool {
    person.as_str().starts_with(GUEST)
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
            go_on_at: None,
            resent: 0,
            saving: None,
        }
    }

    pub(super) async fn tell(&mut self, message: LiveMessageRequest) -> Kept<()> {
        self.line.send.send(message).await.map_err(|_| Then::AGAIN)
    }

    fn come(&mut self, person: LivePerson) {
        self.people.insert(person.connection, person.who);
    }

    fn is_me(&self, by: &Person) -> bool {
        self.people.get(&self.me) == Some(by)
    }
}

pub(super) fn wait_ms(entropy: &dyn Entropy, failures: u32) -> u64 {
    let mut draw = [0; 4];
    let _unlucky = entropy.fill(&mut draw);
    join_wait_ms(failures, u32::from_be_bytes(draw))
}

impl Carrier {
    pub(super) fn new(ports: SharedDocPorts, shared: SharedDoc, rooms: Arc<Rooms>) -> Self {
        let side = PageSide::new(ports.clone(), &shared.page, shared.lock, shared.was_public);
        Self {
            ports,
            shared,
            room: None,
            side,
            replaced: 0,
            replaced_at: None,
            started_over: 0,
            rooms,
        }
    }

    pub(super) fn left(&mut self) {
        if let Some(room) = &mut self.room {
            room.carry.left();
        }
    }

    pub(super) fn room(&mut self) -> Kept<&mut Room> {
        self.room.as_mut().ok_or(Then::AGAIN)
    }

    pub(super) fn enter(&mut self, id: &str) -> Kept<&mut Room> {
        if self.room.as_ref().is_none_or(|room| room.id != id) {
            let carry = self.ports.docs.room_carry().map_err(|_| Then::AGAIN)?;
            self.room = Some(Room {
                id: id.to_owned(),
                carry,
            });
        }
        self.room()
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
        let page = self.side.page().await?;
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
        let mut stay = Stay::new(id, mode, key, desk, line);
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
        let key = self.side.room_key(&page.room, page.key.as_ref()).await?;
        let mode = Some(self.shared.lock.mode());
        let mut stay = self.join(&page.room, mode, key, desk).await?;
        let first = clock::timeout(ANSWER_WAIT, stay.line.receive.recv()).await;
        self.hear(&mut stay, first.ok().flatten()).await?;
        loop {
            self.pump(&mut stay).await?;
            let in_step = self.room()?.carry.is_even() && !stay.desk.has_news;
            status.send_replace(if in_step {
                Carried::InStep
            } else {
                Carried::Behind
            });
            tokio::select! {
                message = stay.line.receive.recv() => self.hear(&mut stay, message).await?,
                event = stay.desk.events.next() => self.local(&mut stay, event).await?,
                save = uploaded(&mut stay.saving) => {
                    stay.saving = None;
                    stay.tell(save?).await?;
                }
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
                if !self.side.may_be(page.mode) {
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
                let ours = self.room()?.ours(&request_id);
                if let Some(request) = ours.filter(|_| stay.is_me(&by)) {
                    return self.ours_came(stay, order, &request);
                }
                match self.room()?.carry.next(order) {
                    Next::Known => Ok(()),
                    Next::Gap => Err(Then::AGAIN),
                    Next::Take => {
                        let cover = (request_id.as_str(), part);
                        let fits = self.take_change(stay, order, &by, cover, &content).await?;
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
                let request = self.room()?.ours(&request_id).ok_or(Then::AGAIN)?;
                self.ours_came(stay, order, &request)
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
                stay.come(person);
                Ok(())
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
                stay.key = self.side.room_key(&stay.room, Some(&key)).await?;
                Ok(())
            }
            LiveMessage::SaveWanted => self.save(stay),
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
        let room = self.room()?;
        let Ok(start) = room.carry.joined(welcome) else {
            tracing::warn!(room = %room.id, "the live service's welcome does not add up");
            self.room = None;
            return Err(Then::AGAIN);
        };
        let Some(saved) = saved.filter(|_| start == Start::Load) else {
            return Ok(());
        };
        let plain = self.side.read_saved(&stay.room, stay.mode, &saved).await?;
        let page = PersonId::new(format!("nessa-page:{}", self.shared.page));
        let fits = match &plain {
            Some(plain) => {
                let several = Outside::Several {
                    person: page,
                    room: None,
                };
                self.carry_in(&mut stay.desk, &several, plain).await?
            }
            None => false,
        };
        let taken = plain
            .as_ref()
            .filter(|_| fits)
            .map(|plain| plain.as_slice());
        let loaded = self.room()?.carry.loaded(taken);
        loaded.map_err(|problem| self.start_anew(problem))
    }

    async fn take_change(
        &mut self,
        stay: &mut Stay,
        order: u64,
        by: &Person,
        (request, part): (&str, ChangePart),
        content: &LiveContent,
    ) -> Kept<bool> {
        if part != ChangePart::Content {
            return self.took(order, Content::Nothing);
        }
        let cover = Cover::Change {
            room: &stay.room.clone(),
            request,
            part,
        };
        let Some(plain) = self.side.open(stay.mode, content, cover).await? else {
            return self.took(order, Content::Unfit);
        };
        let person = outside_person(by);
        let one = Outside::Person(person.clone());
        let mut fits = self.carry_in(&mut stay.desk, &one, &plain).await?;
        if !fits && stay.is_me(by) {
            let copy = self.room()?.carry.copy();
            let copy = copy.map_err(|problem| self.start_anew(problem))?;
            let several = Outside::Several {
                person,
                room: copy.map(|copy| copy.bytes),
            };
            fits = self.carry_in(&mut stay.desk, &several, &plain).await?;
        }
        let content = if fits {
            Content::Taken(&plain)
        } else {
            Content::Unfit
        };
        self.took(order, content)
    }

    fn took(&mut self, order: u64, content: Content<'_>) -> Kept<bool> {
        let took = self.room()?.carry.took(order, content);
        took.map_err(|problem| self.start_anew(problem))
    }

    pub(super) fn start_anew(&mut self, problem: CarryProblem) -> Then {
        tracing::warn!(page = %self.shared.page, ?problem, "reading the room from its beginning again");
        self.room = None;
        Then::AGAIN
    }

    fn ours_came(&mut self, stay: &mut Stay, order: u64, request: &Id) -> Kept<()> {
        self.started_over = 0;
        stay.resent = 0;
        if self.room()?.carry.placed(order, request) == Next::Gap {
            return Err(Then::AGAIN);
        }
        stay.desk.has_news = true;
        Ok(())
    }

    fn refused(&mut self, stay: &mut Stay, request: &str, error: &LiveRefusal) -> Kept<()> {
        let Some(request) = self.room()?.ours(request) else {
            return Ok(());
        };
        match after_change_refusal(error) {
            ChangeThen::SendAgain { after_seconds } => {
                let wait = match after_seconds {
                    Some(seconds) => Duration::from_secs(u64::from(seconds)),
                    None => Duration::from_millis(wait_ms(&*self.ports.entropy, stay.resent)),
                };
                stay.resent += 1;
                stay.go_on_at = Some(clock::now() + wait);
                self.room()?.carry.turned_down(&request, TurnedDown::Later);
                Ok(())
            }
            ChangeThen::NewKey => Err(Then::ReadPage),
            ChangeThen::ReplaceContent => {
                let carry = &mut self.room()?.carry;
                carry.turned_down(&request, TurnedDown::TooLarge);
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
        let Some(cursor) = self.side.open(stay.mode, content, cover).await? else {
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

async fn uploaded(saving: &mut Option<Saving>) -> Kept<LiveMessageRequest> {
    match saving {
        Some(saving) => saving.save.as_mut().await,
        None => std::future::pending().await,
    }
}

pub(super) async fn until(at: Option<Instant>) {
    match at {
        Some(at) => clock::sleep_until(at).await,
        None => std::future::pending().await,
    }
}
