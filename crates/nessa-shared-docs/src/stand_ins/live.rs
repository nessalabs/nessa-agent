use super::live_room::{name, LeavesOut, Line, Room, Sent};
use crate::application::{Answer, LiveService, NewContent, RoomLine, ServiceProblem};
use async_trait::async_trait;
use nessa_cloud_contract::{
    EndReason, KeyRef, LiveContent, LiveMessage, LiveMessageRequest, LivePage, LiveRefusal, Mode,
    PageRole, Person, Refusal, RoomKeyRequest, SavedContent, UploadedContent,
};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::{mpsc, Semaphore};

#[derive(Clone)]
pub enum Fault {
    Passes,
    Offline,
    AnswerLost,
    Malformed,
    SignedOut,
    Slow(Arc<Semaphore>),
    Refused(Refusal),
}

struct Page {
    id: String,
    room: String,
    mode: Mode,
    together: bool,
    revision: u64,
    moved_from: Option<String>,
    waits: bool,
    is_stopped: bool,
    roles: BTreeMap<String, PageRole>,
}

#[derive(Default)]
struct World {
    pages: HashMap<String, Page>,
    rooms: HashMap<String, Room>,
    faults: VecDeque<Fault>,
    cut_after_placing: bool,
    refuse_joins: VecDeque<LiveRefusal>,
    refuse_changes: VecDeque<LiveRefusal>,
    made: u64,
    replaced: usize,
}

#[derive(Clone)]
pub struct StandInLive {
    world: Arc<Mutex<World>>,
    account: String,
}

fn refused<T>(refusal: Refusal) -> Answer<T> {
    Err(ServiceProblem::Refused(Box::new(refusal)))
}

fn not_found<T>() -> Answer<T> {
    refused(Refusal::NotFound {
        message: String::new(),
    })
}

fn id(world: &mut World, kind: &str) -> String {
    world.made += 1;
    format!("{kind}_{:032x}", world.made)
}

impl World {
    fn view(&self, page: &Page, room: &Room, account: &str) -> LivePage {
        let role = page.roles.get(account).copied();
        let owns = role == Some(PageRole::Owner);
        let may_come = owns || (page.together && !page.waits);
        LivePage {
            page: page.id.clone(),
            room: room.id.clone(),
            revision: page.revision,
            mode: room.mode,
            together: page.together,
            anyone: None,
            key: room.key.clone(),
            generation: room.generation,
            role,
            live_role: role.filter(|_| may_come).map(|role| {
                if page.is_stopped {
                    PageRole::View
                } else {
                    role
                }
            }),
            keys_needed: None,
            moved_from: page.moved_from.clone().filter(|_| owns),
            waits_for_content: owns.then_some(page.waits),
            has_content: owns.then_some(page.waits || room.head > 0),
        }
    }

    fn page_of(&self, room: &str) -> Option<&Page> {
        let is_here = |page: &&Page| page.room == room || page.moved_from.as_deref() == Some(room);
        self.pages.values().find(is_here)
    }
}

impl StandInLive {
    pub fn new(owner: &str) -> Self {
        Self {
            world: Arc::default(),
            account: owner.to_owned(),
        }
    }

    pub fn as_account(&self, account: &str) -> Self {
        Self {
            world: self.world.clone(),
            account: account.to_owned(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn publish(&self, page: &str, mode: Mode) -> String {
        let mut world = self.lock();
        let room = id(&mut world, "room");
        world
            .rooms
            .insert(room.clone(), Room::new(room.clone(), mode));
        let page = Page {
            id: page.to_owned(),
            room: room.clone(),
            mode,
            together: true,
            revision: 1,
            moved_from: None,
            waits: false,
            is_stopped: false,
            roles: BTreeMap::from([(self.account.clone(), PageRole::Owner)]),
        };
        world.pages.insert(page.id.clone(), page);
        room
    }

    pub fn change_mode(&self, page: &str, mode: Mode) -> String {
        let mut world = self.lock();
        let room = id(&mut world, "room");
        world
            .rooms
            .insert(room.clone(), Room::new(room.clone(), mode));
        let World { pages, rooms, .. } = &mut *world;
        if let Some(page) = pages.get_mut(page) {
            if let Some(old) = rooms.get_mut(&page.room) {
                old.end(EndReason::Moved);
                old.is_old = true;
                if !page.waits {
                    page.waits = !old.is_empty();
                    page.moved_from = Some(old.id.clone());
                }
            }
            page.room = room.clone();
            page.mode = mode;
            page.revision += 1;
        }
        room
    }

    pub fn open_by_link(&self, page: &str, key: KeyRef) -> String {
        let room = self.change_mode(page, Mode::Private);
        if let Some(opened) = self.lock().rooms.get_mut(&room) {
            opened.key = Some(key);
        }
        room
    }

    pub fn stop(&self, page: &str) {
        if let Some(page) = self.lock().pages.get_mut(page) {
            page.is_stopped = true;
        }
    }

    pub fn invite(&self, page: &str, account: &str, role: PageRole) {
        if let Some(page) = self.lock().pages.get_mut(page) {
            page.roles.insert(account.to_owned(), role);
        }
    }

    pub fn remove(&self, page: &str, account: &str) {
        let mut world = self.lock();
        let Some(page) = world.pages.get_mut(page) else {
            return;
        };
        page.roles.remove(account);
        let room = page.room.clone();
        if let Some(room) = world.rooms.get_mut(&room) {
            let gone = |line: &Line| name(&line.person) == account;
            let gone: Vec<String> = room
                .lines
                .iter()
                .filter(|line| gone(line))
                .map(|line| line.connection.clone())
                .collect();
            for connection in gone {
                if let Some(line) = room.lines.iter().find(|line| line.connection == connection) {
                    let _gone = line.out.try_send(LiveMessage::Ended {
                        reason: EndReason::Removed,
                    });
                }
                room.leave(&connection);
            }
        }
    }

    pub fn end(&self, room: &str, reason: EndReason) {
        if let Some(room) = self.lock().rooms.get_mut(room) {
            room.end(reason);
        }
    }

    pub fn put_back_unsaved(&self, room: &str) {
        if let Some(room) = self.lock().rooms.get_mut(room) {
            room.put_back_unsaved();
        }
    }

    pub fn forget_room(&self, room: &str) {
        self.lock().rooms.remove(room);
    }

    pub fn cut(&self, room: &str) {
        if let Some(room) = self.lock().rooms.get_mut(room) {
            room.lines.clear();
        }
    }

    pub fn leave_out_a_change(&self, room: &str, how: Option<LeavesOut>) {
        if let Some(room) = self.lock().rooms.get_mut(room) {
            room.leaves_out = how;
        }
    }

    pub fn answer_with_other_bytes(&self, room: &str, others: &[u8]) {
        if let Some(room) = self.lock().rooms.get_mut(room) {
            for stored in room.contents.values_mut() {
                others.clone_into(stored);
            }
        }
    }

    pub fn cut_after_placing(&self) {
        self.lock().cut_after_placing = true;
    }

    pub fn fail_next(&self, fault: Fault) {
        self.lock().faults.push_back(fault);
    }

    pub fn clear_faults(&self) {
        self.lock().faults.clear();
    }

    pub fn refuse_next_join(&self, refusal: LiveRefusal) {
        self.lock().refuse_joins.push_back(refusal);
    }

    pub fn refuse_next_change(&self, refusal: LiveRefusal) {
        self.lock().refuse_changes.push_back(refusal);
    }

    pub fn ask_for_a_copy(&self, room: &str) {
        let mut world = self.lock();
        let Some(room) = world.rooms.get_mut(room) else {
            return;
        };
        let host = room.host();
        let host = host.and_then(|host| {
            room.lines
                .iter()
                .find(|line| line.connection == host.connection)
        });
        if let Some(line) = host {
            let _gone = line.out.try_send(LiveMessage::SaveWanted);
        }
    }

    pub fn saved_through(&self, room: &str) -> Option<u64> {
        let world = self.lock();
        let saved = world.rooms.get(room)?.saved.as_ref()?;
        Some(saved.through)
    }

    pub fn head(&self, room: &str) -> u64 {
        self.lock().rooms.get(room).map_or(0, |room| room.head)
    }

    pub fn times_replaced(&self) -> usize {
        self.lock().replaced
    }

    pub fn stored_in(&self, room: &str) -> Vec<Vec<u8>> {
        let world = self.lock();
        let room = world.rooms.get(room);
        room.map(Room::everything_stored).unwrap_or_default()
    }

    pub fn everything_stored(&self) -> Vec<Vec<u8>> {
        let world = self.lock();
        let stored = world.rooms.values().flat_map(Room::everything_stored);
        stored.collect()
    }

    async fn call<T>(&self, step: impl FnOnce(&mut World) -> Answer<T>) -> Answer<T> {
        let fault = self.lock().faults.pop_front();
        match fault {
            Some(Fault::Offline) => Err(ServiceProblem::Unavailable),
            Some(Fault::Malformed) => Err(ServiceProblem::Malformed),
            Some(Fault::SignedOut) => Err(ServiceProblem::SignInRequired),
            Some(Fault::Refused(refusal)) => refused(refusal),
            Some(Fault::AnswerLost) => {
                let _landed = step(&mut self.lock());
                Err(ServiceProblem::Unavailable)
            }
            Some(Fault::Slow(gate)) => {
                if let Ok(permit) = gate.acquire().await {
                    permit.forget();
                }
                step(&mut self.lock())
            }
            Some(Fault::Passes) | None => step(&mut self.lock()),
        }
    }

    fn owned<'a>(&self, world: &'a World, room: &str) -> Answer<&'a Page> {
        let page = world.page_of(room);
        let owns = |page: &&Page| page.roles.get(&self.account) == Some(&PageRole::Owner);
        page.filter(owns).map_or_else(not_found, Ok)
    }

    fn current(&self, world: &World, room: &str, revision: u64) -> Answer<String> {
        let page = self.owned(world, room)?;
        if page.room != room {
            return not_found();
        }
        if page.revision != revision {
            return refused(Refusal::Changed {
                message: String::new(),
                current: page.revision,
            });
        }
        Ok(page.id.clone())
    }

    fn join(&self, world: &mut World, room: &str, line: (Line, LiveMessageRequest)) {
        let (mut line, message) = line;
        let refuse = |line: &Line, error| {
            let _gone = line.out.try_send(LiveMessage::Refused {
                request_id: None,
                error,
            });
        };
        if let Some(refusal) = world.refuse_joins.pop_front() {
            return refuse(&line, refusal);
        }
        let view = world.rooms.get(room).and_then(|room| {
            let page = world.page_of(&room.id)?;
            let view = world.view(page, room, &self.account);
            view.live_role.map(|role| (view, role))
        });
        match (view, message) {
            (Some((view, role)), LiveMessageRequest::Join { held, .. }) => {
                let Some(room) = world.rooms.get_mut(room) else {
                    return;
                };
                line.role = if room.is_old { PageRole::View } else { role };
                room.join(line, held, view);
            }
            _ => refuse(
                &line,
                LiveRefusal::NotFound {
                    message: String::new(),
                },
            ),
        }
    }

    fn heard(&self, room: &str, connection: &str, message: LiveMessageRequest) -> bool {
        let mut world = self.lock();
        let refusal = match &message {
            LiveMessageRequest::Change { .. } => world.refuse_changes.pop_front(),
            _ => None,
        };
        let cut = matches!(message, LiveMessageRequest::Change { .. })
            && std::mem::take(&mut world.cut_after_placing);
        let Some(room) = world.rooms.get_mut(room) else {
            return false;
        };
        let line = room.lines.iter().find(|line| line.connection == connection);
        let Some(out) = line.map(|line| line.out.clone()) else {
            return false;
        };
        let answer = match message {
            LiveMessageRequest::Join { .. } => return false,
            LiveMessageRequest::Change {
                request_id,
                part,
                content,
                ..
            } => {
                let sent = Sent {
                    request: request_id.clone(),
                    part,
                    content,
                };
                let placed = refusal.map_or_else(|| room.change(connection, sent), Err);
                Some(match placed {
                    Ok(order) => LiveMessage::Placed {
                        request_id,
                        order,
                        at_ms: 1,
                    },
                    Err(error) => LiveMessage::Refused {
                        request_id: Some(request_id),
                        error,
                    },
                })
            }
            LiveMessageRequest::Signal { content } => {
                let from = connection.to_owned();
                room.tell_others(connection, &LiveMessage::Signal { from, content });
                None
            }
            LiveMessageRequest::Save {
                request_id,
                as_host,
                through,
                content,
                key,
            } => {
                let saved = SavedContent {
                    through,
                    content,
                    key,
                    request_id: request_id.clone(),
                };
                Some(match room.save(connection, as_host, saved.clone()) {
                    Ok(()) => LiveMessage::Saved {
                        request_id: Some(request_id),
                        saved,
                    },
                    Err(error) => LiveMessage::Refused {
                        request_id: Some(request_id),
                        error,
                    },
                })
            }
        };
        if cut {
            room.lines.retain(|line| line.connection != connection);
            return false;
        }
        answer.is_none_or(|answer| out.try_send(answer).is_ok())
    }
}

#[async_trait]
impl LiveService for StandInLive {
    async fn page(&self, page: &str) -> Answer<LivePage> {
        self.call(|world| {
            let found = world.pages.get(page);
            let found = found.and_then(|page| Some((page, world.rooms.get(&page.room)?)));
            match found {
                Some((page, room)) if page.roles.contains_key(&self.account) => {
                    Ok(world.view(page, room, &self.account))
                }
                _ => not_found(),
            }
        })
        .await
    }

    async fn set_key(&self, room: &str, request: &RoomKeyRequest) -> Answer<LivePage> {
        self.call(|world| {
            let page = self.current(world, room, request.revision)?;
            if let Some(room) = world.rooms.get_mut(room) {
                room.key = Some(request.key.clone());
                let key = request.key.clone();
                room.tell_others("", &LiveMessage::RoomKey { key });
            }
            world.changed(&page, room, &self.account)
        })
        .await
    }

    async fn upload(&self, room: &str, digest: &str, bytes: Vec<u8>) -> Answer<UploadedContent> {
        self.call(|world| {
            if world.page_of(room).is_none() {
                return not_found();
            }
            let content = UploadedContent {
                digest: digest.to_owned(),
                bytes: bytes.len() as u64,
            };
            if crate::application::digest_of(&bytes) != digest {
                return refused(Refusal::WrongDigest {
                    message: String::new(),
                });
            }
            if let Some(room) = world.rooms.get_mut(room) {
                room.contents.insert(digest.to_owned(), bytes);
            }
            Ok(content)
        })
        .await
    }

    async fn read(&self, room: &str, content: &UploadedContent) -> Answer<Vec<u8>> {
        self.call(|world| {
            let room = world.rooms.get(room);
            let stored = room.and_then(|room| room.contents.get(&content.digest));
            stored.cloned().map_or_else(not_found, Ok)
        })
        .await
    }

    async fn replace(&self, room: &str, new: &NewContent) -> Answer<LivePage> {
        self.call(|world| {
            let page = self.current(world, room, new.revision)?;
            let Some(found) = world.rooms.get_mut(room) else {
                return not_found();
            };
            if !found.has(&new.content) {
                return refused(Refusal::ContentMissing {
                    message: String::new(),
                });
            }
            if new.through != found.head {
                return refused(Refusal::Changed {
                    message: String::new(),
                    current: new.revision,
                });
            }
            if new.key != found.key || (found.mode == Mode::Private && new.key.is_none()) {
                return refused(Refusal::InvalidRequest {
                    message: String::new(),
                    field: None,
                });
            }
            found.head += 1;
            found.generation += 1;
            found.changes.clear();
            found.saved = Some(SavedContent {
                through: found.head,
                content: new.content.clone(),
                key: new.key.clone(),
                request_id: new.request.clone(),
            });
            found.end(EndReason::Replaced);
            world.replaced += 1;
            if let Some(page) = world.pages.get_mut(&page) {
                page.waits = false;
            }
            world.changed(&page, room, &self.account)
        })
        .await
    }

    async fn connect(&self, room: &str) -> Answer<RoomLine> {
        let (send, mut heard) = mpsc::channel(64);
        let (out, receive) = mpsc::channel(256);
        let connection = self.call(|world| Ok(id(world, "connection"))).await?;
        let service = self.clone();
        let room = room.to_owned();
        tokio::spawn(async move {
            let Some(first) = heard.recv().await else {
                return;
            };
            let line = Line {
                connection: connection.clone(),
                person: Person::Account {
                    account: service.account.clone(),
                },
                role: PageRole::View,
                out,
            };
            service.join(&mut service.lock(), &room, (line, first));
            while let Some(message) = heard.recv().await {
                if !service.heard(&room, &connection, message) {
                    break;
                }
            }
            if let Some(room) = service.lock().rooms.get_mut(&room) {
                room.leave(&connection);
            }
        });
        Ok(RoomLine { send, receive })
    }
}

impl World {
    fn changed(&mut self, page: &str, room: &str, account: &str) -> Answer<LivePage> {
        if let Some(page) = self.pages.get_mut(page) {
            page.revision += 1;
        }
        match (self.pages.get(page), self.rooms.get(room)) {
            (Some(page), Some(room)) => Ok(self.view(page, room, account)),
            _ => not_found(),
        }
    }
}

pub(super) fn stored(content: &LiveContent) -> Vec<u8> {
    let text = match content {
        LiveContent::Open { data } => data,
        LiveContent::Locked { sealed, .. } => sealed,
    };
    nessa_cloud_sealing::from_text(text).map_or_else(|_| Vec::new(), |bytes| bytes.to_vec())
}
