use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};

use nessa_conversation_core::ConversationId;
use nessa_services_core::{last_lines, may_start, plain, Asked, Run, StartAnswer};
use nessa_timer::clock;
use tokio::sync::watch;

use super::keeping;
use super::slot::{entry, Slot};
use super::{Keeper, LogPart, Logs, Places, Ports, ServiceStore, StoreProblem};
use crate::domain::{Actor, Entry, Port, Service, ServiceCommand, ServiceId, ServiceName, What};

pub const MOST_RUNNING: usize = 8;
pub const MOST_KEPT: usize = 32;
pub const LONGEST_LOG: usize = 28 * 1024;
const LONGEST_NOTE: Duration = Duration::from_secs(2);
pub const LONGEST_STOP: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunLog {
    pub run: u32,
    pub text: String,
    pub cut: bool,
}

#[derive(Clone, Debug)]
pub struct StartRequest {
    pub chat: ConversationId,
    pub name: ServiceName,
    pub command: ServiceCommand,
    pub folder: PathBuf,
    pub port: Option<Port>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Started {
    Now(Service),
    Already(Service),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    CannotKeepHere,
    ChatIsElsewhere,
    PortTaken,
    AnotherCommandRuns,
    IsStopping,
    TooMany,
    ChatIsGoing,
    NoSuchService,
    StillRuns,
    NotRecorded,
    EndNotRecorded,
    Unavailable,
}

impl NotDone {
    fn word(&self) -> &'static str {
        match self {
            Self::CannotKeepHere => "cannot-keep-here",
            Self::ChatIsElsewhere => "chat-is-elsewhere",
            Self::PortTaken => "port-taken",
            Self::AnotherCommandRuns => "another-command-runs",
            Self::IsStopping => "is-stopping",
            Self::TooMany => "too-many",
            Self::ChatIsGoing => "chat-is-going",
            Self::NoSuchService => "no-such-service",
            Self::StillRuns => "still-runs",
            Self::NotRecorded => "not-recorded",
            Self::EndNotRecorded => "end-not-recorded",
            Self::Unavailable => "unavailable",
        }
    }
}

pub(super) struct Parts {
    pub(super) keeper: Arc<dyn Keeper>,
    pub(super) store: Arc<dyn ServiceStore>,
    pub(super) ports: Arc<dyn Ports>,
    pub(super) logs: Arc<dyn Logs>,
    places: OnceLock<Arc<dyn Places>>,
    pub(super) changes: watch::Sender<u64>,
    slots: Mutex<HashMap<ServiceId, Arc<Slot>>>,
    going: Mutex<HashSet<ConversationId>>,
    leaving: Mutex<HashMap<ConversationId, usize>>,
    starts: tokio::sync::Mutex<()>,
}

struct Refusal {
    of: Option<Arc<Slot>>,
    entry: Entry,
}

pub struct StaysStill {
    parts: Arc<Parts>,
    chat: ConversationId,
}

impl Drop for StaysStill {
    fn drop(&mut self) {
        let mut leaving = self.parts.leaving();
        if let Some(count) = leaving.get_mut(&self.chat) {
            *count -= 1;
            if *count == 0 {
                leaving.remove(&self.chat);
            }
        }
    }
}

#[derive(Clone)]
pub struct Services {
    parts: Arc<Parts>,
}

impl Services {
    pub async fn open(
        keeper: Arc<dyn Keeper>,
        store: Arc<dyn ServiceStore>,
        ports: Arc<dyn Ports>,
        logs: Arc<dyn Logs>,
    ) -> Result<Self, StoreProblem> {
        let saved = store.all().await?;
        let parts = Arc::new(Parts {
            keeper,
            store,
            ports,
            logs,
            places: OnceLock::new(),
            changes: watch::Sender::new(0),
            slots: Mutex::default(),
            going: Mutex::default(),
            leaving: Mutex::default(),
            starts: tokio::sync::Mutex::new(()),
        });
        for service in saved {
            let is_over = service.run.state().is_over();
            let slot = parts.keep(service);
            if !is_over {
                keeping::take_back(parts.clone(), slot);
            }
        }
        Ok(Self { parts })
    }

    pub fn attach(&self, places: Arc<dyn Places>) {
        assert!(self.parts.places.set(places).is_ok(), "places wired once");
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.parts.changes.subscribe()
    }

    pub fn of_chat(&self, chat: &ConversationId) -> Vec<Service> {
        let mut found: Vec<_> = self
            .parts
            .of_chat(chat)
            .iter()
            .map(|slot| slot.now())
            .collect();
        found.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
        found
    }

    pub fn find(&self, id: &ServiceId) -> Option<Service> {
        self.parts.slot(id).map(|slot| slot.now())
    }

    pub async fn start(&self, asked: StartRequest, by: Actor) -> Result<Started, NotDone> {
        let parts = self.parts.clone();
        finish(async move {
            let (chat, name) = (asked.chat.clone(), asked.name.clone());
            let alone = parts.starts.lock().await;
            let answer = parts.start(asked, by.clone()).await;
            let refusal = answer.as_ref().err();
            let refusal = refusal.map(|why| parts.refusal(chat, name, by, why));
            drop(alone);
            if let Some(refusal) = refusal {
                parts.refused(refusal).await;
            }
            answer
        })
        .await
    }

    pub async fn start_again(&self, id: &ServiceId, by: Actor) -> Result<Started, NotDone> {
        let service = self.find(id).ok_or(NotDone::NoSuchService)?;
        let asked = StartRequest {
            chat: service.chat,
            name: service.name,
            command: service.command,
            folder: service.folder,
            port: service.port,
        };
        self.start(asked, by).await
    }

    pub async fn refuse_elsewhere(
        &self,
        chat: ConversationId,
        name: ServiceName,
        by: Actor,
    ) -> NotDone {
        let why = NotDone::ChatIsElsewhere;
        let alone = self.parts.starts.lock().await;
        let refusal = self.parts.refusal(chat, name, by, &why);
        drop(alone);
        self.parts.refused(refusal).await;
        why
    }

    pub async fn stop(&self, id: &ServiceId, by: Actor) -> Result<Service, NotDone> {
        let slot = self.parts.slot(id).ok_or(NotDone::NoSuchService)?;
        let parts = self.parts.clone();
        finish(async move {
            let answer = parts.stop(&slot, by.clone()).await;
            if let Err(why) = &answer {
                parts.refused_of(&slot, by, why).await;
            }
            answer
        })
        .await
    }

    pub async fn remove(&self, id: &ServiceId, by: Actor) -> Result<(), NotDone> {
        let slot = self.parts.slot(id).ok_or(NotDone::NoSuchService)?;
        let parts = self.parts.clone();
        finish(async move {
            let _alone = parts.starts.lock().await;
            let answer = parts.remove(&slot, by.clone()).await;
            if let Err(why) = &answer {
                parts.refused_of(&slot, by, why).await;
            }
            answer
        })
        .await
    }

    pub async fn log(&self, id: &ServiceId) -> Result<RunLog, NotDone> {
        let service = self.find(id).ok_or(NotDone::NoSuchService)?;
        let run = service.run.number();
        let read = self.parts.logs.tail(id, run).await;
        let LogPart { text, cut } = read.map_err(|_| NotDone::Unavailable)?;
        let whole = plain(&text);
        let text = last_lines(&whole, LONGEST_LOG);
        Ok(RunLog {
            run,
            cut: cut || text.len() < whole.len(),
            text: text.to_owned(),
        })
    }

    pub fn standing(&self) -> HashMap<ConversationId, Vec<Service>> {
        let mut chats: HashMap<_, Vec<_>> = HashMap::new();
        for slot in self.parts.slots().values() {
            let service = slot.now();
            chats.entry(service.chat.clone()).or_default().push(service);
        }
        for services in chats.values_mut() {
            services.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
        }
        chats
    }

    pub fn sessions(&self) -> HashSet<u32> {
        let slots = self.parts.slots();
        slots.values().filter_map(|slot| slot.session()).collect()
    }

    pub async fn stays_still(&self, chat: &ConversationId) -> Option<StaysStill> {
        let still = {
            let mut leaving = self.parts.leaving();
            *leaving.entry(chat.clone()).or_default() += 1;
            StaysStill {
                parts: self.parts.clone(),
                chat: chat.clone(),
            }
        };
        drop(self.parts.starts.lock().await);
        let slots = self.parts.of_chat(chat);
        let is_over = |slot: &Arc<Slot>| slot.now().run.state().is_over();
        slots.iter().all(is_over).then_some(still)
    }

    pub async fn chat_left(&self, chat: &ConversationId) -> Result<(), NotDone> {
        let (parts, chat) = (self.parts.clone(), chat.clone());
        finish(async move {
            drop(parts.starts.lock().await);
            parts.stop_all(&chat, Actor::ChatLeft).await
        })
        .await
    }

    pub async fn chat_goes(&self, chat: &ConversationId) -> Result<(), NotDone> {
        let (parts, chat) = (self.parts.clone(), chat.clone());
        finish(async move {
            parts.going().insert(chat.clone());
            drop(parts.starts.lock().await);
            parts.stop_all(&chat, Actor::ChatDeleted).await?;
            let _alone = parts.starts.lock().await;
            for slot in parts.of_chat(&chat) {
                parts.remove(&slot, Actor::ChatDeleted).await?;
            }
            Ok(())
        })
        .await
    }
}
async fn finish<T: Send + 'static>(
    work: impl Future<Output = Result<T, NotDone>> + Send + 'static,
) -> Result<T, NotDone> {
    tokio::spawn(work)
        .await
        .unwrap_or(Err(NotDone::Unavailable))
}

impl Parts {
    fn slots(&self) -> std::sync::MutexGuard<'_, HashMap<ServiceId, Arc<Slot>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn going(&self) -> std::sync::MutexGuard<'_, HashSet<ConversationId>> {
        self.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn leaving(&self) -> std::sync::MutexGuard<'_, HashMap<ConversationId, usize>> {
        self.leaving.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn slot(&self, id: &ServiceId) -> Option<Arc<Slot>> {
        self.slots().get(id).cloned()
    }

    fn of_chat(&self, chat: &ConversationId) -> Vec<Arc<Slot>> {
        let slots = self.slots();
        let of_it = slots.values().filter(|slot| slot.now().chat == *chat);
        of_it.cloned().collect()
    }

    fn keep(&self, service: Service) -> Arc<Slot> {
        let id = service.id.clone();
        let slot = Arc::new(Slot::new(service));
        self.slots().insert(id, slot.clone());
        slot
    }

    pub(super) fn changed(&self) {
        self.changes
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    fn refusal(
        &self,
        chat: ConversationId,
        name: ServiceName,
        by: Actor,
        why: &NotDone,
    ) -> Refusal {
        let what = What::Refused { why: why.word() };
        let mut slots = self.of_chat(&chat).into_iter();
        let of = slots.find(|slot| slot.now().name == name);
        let entry = Entry {
            at: clock::wall_now(),
            by,
            service: of.as_ref().map(|slot| slot.now().id),
            chat,
            name,
            run: None,
            what,
        };
        Refusal { of, entry }
    }

    async fn refused(&self, refusal: Refusal) {
        if let Some(slot) = refusal.of {
            return slot.refused(self, refusal.entry).await;
        }
        if let Err(problem) = self.store.note(refusal.entry).await {
            tracing::warn!(problem = %problem.0, "a refusal could not be written down");
        }
    }

    async fn refused_of(self: &Arc<Self>, slot: &Arc<Slot>, by: Actor, why: &NotDone) {
        let (parts, slot) = (self.clone(), slot.clone());
        let what = What::Refused { why: why.word() };
        let refused = entry(&slot.now(), by, what);
        let noted = tokio::spawn(async move { slot.refused(&parts, refused).await });
        let _ = clock::timeout(LONGEST_NOTE, noted).await;
    }

    async fn stop_all(self: &Arc<Self>, chat: &ConversationId, by: Actor) -> Result<(), NotDone> {
        let stops = self.of_chat(chat).into_iter().map(|slot| {
            let (parts, by) = (self.clone(), by.clone());
            tokio::spawn(async move {
                let answer = parts.stop(&slot, by.clone()).await;
                if let Err(why) = &answer {
                    parts.refused_of(&slot, by, why).await;
                }
                answer
            })
        });
        let stops: Vec<_> = stops.collect();
        let mut held_back = None;
        for stop in stops {
            match stop.await {
                Ok(Ok(_)) => {}
                Ok(Err(why)) => held_back = Some(why),
                Err(_) => held_back = Some(NotDone::Unavailable),
            }
        }
        held_back.map_or(Ok(()), Err)
    }

    async fn start(self: &Arc<Self>, asked: StartRequest, by: Actor) -> Result<Started, NotDone> {
        if !self.keeper.can_keep() {
            return Err(NotDone::CannotKeepHere);
        }
        if self.leaving().contains_key(&asked.chat) {
            return Err(NotDone::ChatIsElsewhere);
        }
        let places = self.places.get().ok_or(NotDone::Unavailable)?;
        match places.works_here(&asked.chat).await {
            Some(true) => {}
            Some(false) => return Err(NotDone::ChatIsElsewhere),
            None => return Err(NotDone::Unavailable),
        }
        let of_chat = self.of_chat(&asked.chat);
        let before = of_chat.iter().find(|slot| slot.now().name == asked.name);
        let running = of_chat
            .iter()
            .filter(|slot| !slot.now().run.state().is_over())
            .count();
        let now = before.map(|slot| slot.now());
        let same = now.as_ref().is_some_and(|now| {
            now.command == asked.command && now.port == asked.port && now.folder == asked.folder
        });
        let question = Asked {
            now: now.as_ref().map(|now| now.run.state()),
            same_command: same,
            others_running: running,
            chat_is_going: self.going().contains(&asked.chat),
        };
        match may_start(question, MOST_RUNNING) {
            StartAnswer::Start => {}
            StartAnswer::RunsAlready => {
                return now.map(Started::Already).ok_or(NotDone::Unavailable)
            }
            StartAnswer::AnotherCommandRuns => return Err(NotDone::AnotherCommandRuns),
            StartAnswer::IsStopping => return Err(NotDone::IsStopping),
            StartAnswer::TooMany => return Err(NotDone::TooMany),
            StartAnswer::ChatIsGoing => return Err(NotDone::ChatIsGoing),
        }
        if before.is_none() && of_chat.len() >= MOST_KEPT {
            return Err(NotDone::TooMany);
        }
        if let Some(port) = asked.port {
            if self.ports.answers(port).await {
                return Err(NotDone::PortTaken);
            }
        }
        let run = match &now {
            Some(now) => now.run.again().ok_or(NotDone::Unavailable)?,
            None => Run::first(),
        };
        let service = Service {
            id: now.map_or_else(ServiceId::mint, |now| now.id),
            chat: asked.chat,
            name: asked.name,
            command: asked.command,
            folder: asked.folder,
            port: asked.port,
            run,
            started_at: clock::wall_now(),
        };
        let entry = entry(&service, by, What::StartAsked);
        let slot = match before {
            Some(slot) => slot.clone(),
            None => Arc::new(Slot::new(service.clone())),
        };
        slot.begin(self, service.clone(), entry).await?;
        if before.is_none() {
            self.slots().insert(service.id.clone(), slot.clone());
            self.changed();
        }
        keeping::start(self.clone(), slot);
        Ok(Started::Now(service))
    }

    async fn stop(self: &Arc<Self>, slot: &Arc<Slot>, by: Actor) -> Result<Service, NotDone> {
        let (parts, slot) = (self.clone(), slot.clone());
        let stopped = tokio::spawn(async move {
            let mut seen = slot.watch();
            let asked = slot.ask_stop(&parts, by).await?;
            let ended = parts.ended(&mut seen, asked).await?;
            match slot.settle(&parts).await {
                Ok(()) => Ok(ended),
                Err(_) => Err(NotDone::EndNotRecorded),
            }
        });
        match clock::timeout(LONGEST_STOP, stopped).await {
            Ok(answer) => answer.unwrap_or(Err(NotDone::Unavailable)),
            Err(_) => Err(NotDone::StillRuns),
        }
    }

    async fn ended(
        &self,
        seen: &mut watch::Receiver<Service>,
        asked: Service,
    ) -> Result<Service, NotDone> {
        loop {
            let now = seen.borrow_and_update().clone();
            if now.run.number() != asked.run.number() {
                return Ok(asked);
            }
            match now.run.state() {
                state if state.is_over() => return Ok(now),
                nessa_services_core::State::StillRunning => return Err(NotDone::StillRuns),
                _ => {}
            }
            if seen.changed().await.is_err() {
                return Err(NotDone::Unavailable);
            }
        }
    }

    async fn remove(&self, slot: &Slot, by: Actor) -> Result<(), NotDone> {
        let service = slot.now();
        if self.slot(&service.id).is_none() {
            return Err(NotDone::NoSuchService);
        }
        slot.remove(self, by).await?;
        self.logs.remove(&service.id).await;
        self.slots().remove(&service.id);
        self.changed();
        Ok(())
    }
}
