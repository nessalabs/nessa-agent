use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use nessa_conversation_core::ConversationId;
use nessa_services_core::{last_lines, may_start, plain, Asked, Event, Run, StartAnswer};
use tokio::sync::watch;

use super::keeping::{self, Slot};
use super::{Keeper, LogPart, Logs, Ports, ServiceStore, StoreProblem};
use crate::domain::{Actor, Entry, Port, Service, ServiceCommand, ServiceId, ServiceName, What};

pub const MOST_RUNNING: usize = 8;
pub const MOST_KEPT: usize = 32;
pub const LONGEST_LOG: usize = 28 * 1024;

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
    PortTaken,
    AnotherCommandRuns,
    IsStopping,
    TooMany,
    ChatIsGoing,
    NoSuchService,
    StillRuns,
    NotRecorded,
    Unavailable,
}

impl NotDone {
    fn word(&self) -> &'static str {
        match self {
            Self::CannotKeepHere => "cannot-keep-here",
            Self::PortTaken => "port-taken",
            Self::AnotherCommandRuns => "another-command-runs",
            Self::IsStopping => "is-stopping",
            Self::TooMany => "too-many",
            Self::ChatIsGoing => "chat-is-going",
            Self::NoSuchService => "no-such-service",
            Self::StillRuns => "still-runs",
            Self::NotRecorded => "not-recorded",
            Self::Unavailable => "unavailable",
        }
    }
}

pub(super) struct Parts {
    pub(super) keeper: Arc<dyn Keeper>,
    pub(super) store: Arc<dyn ServiceStore>,
    pub(super) ports: Arc<dyn Ports>,
    pub(super) logs: Arc<dyn Logs>,
    pub(super) changes: watch::Sender<u64>,
    slots: Mutex<HashMap<ServiceId, Arc<Slot>>>,
    going: Mutex<HashSet<ConversationId>>,
    starts: tokio::sync::Mutex<()>,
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
            changes: watch::Sender::new(0),
            slots: Mutex::default(),
            going: Mutex::default(),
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
            let answer = parts.start(asked, by.clone()).await;
            if let Err(why) = &answer {
                parts.refused(chat, name, by, why).await;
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

    pub async fn stop(&self, id: &ServiceId, by: Actor) -> Result<Service, NotDone> {
        let slot = self.parts.slot(id).ok_or(NotDone::NoSuchService)?;
        let parts = self.parts.clone();
        finish(async move { parts.stop(&slot, by).await }).await
    }

    pub async fn remove(&self, id: &ServiceId, by: Actor) -> Result<(), NotDone> {
        let slot = self.parts.slot(id).ok_or(NotDone::NoSuchService)?;
        let parts = self.parts.clone();
        finish(async move {
            let _alone = parts.starts.lock().await;
            parts.remove(&slot, by).await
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

    pub async fn chat_goes(&self, chat: &ConversationId) -> Result<(), NotDone> {
        let (parts, chat) = (self.parts.clone(), chat.clone());
        finish(async move {
            parts.going().insert(chat.clone());
            drop(parts.starts.lock().await);
            let slots = parts.of_chat(&chat);
            let stops = slots.iter().map(|slot| {
                let (parts, slot) = (parts.clone(), slot.clone());
                tokio::spawn(async move { parts.stop(&slot, Actor::ChatDeleted).await })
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
            if let Some(why) = held_back {
                return Err(why);
            }
            for slot in &slots {
                parts.remove(slot, Actor::ChatDeleted).await?;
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

    async fn refused(&self, chat: ConversationId, name: ServiceName, by: Actor, why: &NotDone) {
        let entry = Entry {
            by,
            chat,
            name,
            run: None,
            what: What::Refused { why: why.word() },
        };
        if let Err(problem) = self.store.note(entry).await {
            tracing::warn!(problem = %problem.0, "a refused start could not be written down");
        }
    }

    async fn start(self: &Arc<Self>, asked: StartRequest, by: Actor) -> Result<Started, NotDone> {
        if !self.keeper.can_keep() {
            return Err(NotDone::CannotKeepHere);
        }
        let _alone = self.starts.lock().await;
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
        };
        let entry = keeping::entry(&service, by, What::StartAsked);
        self.store
            .put(&service, Some(entry))
            .await
            .map_err(|_| NotDone::NotRecorded)?;
        let slot = match before {
            Some(slot) => {
                slot.replace(service.clone());
                slot.clone()
            }
            None => self.keep(service.clone()),
        };
        self.changed();
        keeping::start(self.clone(), slot);
        Ok(Started::Now(service))
    }

    async fn stop(&self, slot: &Slot, by: Actor) -> Result<Service, NotDone> {
        let mut seen = slot.watch();
        let asked = slot.now();
        let number = asked.run.number();
        if asked.run.state().is_over() {
            return Ok(asked);
        }
        let entry = keeping::entry(&asked, by, What::StopAsked);
        slot.apply(self, number, Event::StopAsked, Some(entry))
            .await
            .map_err(|_| NotDone::NotRecorded)?;
        loop {
            let now = seen.borrow_and_update().clone();
            if now.run.number() != number {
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
        if !service.run.state().is_over() {
            return Err(NotDone::StillRuns);
        }
        let entry = keeping::entry(&service, by, What::Removed);
        self.store
            .remove(&service.id, entry)
            .await
            .map_err(|_| NotDone::NotRecorded)?;
        self.logs.remove(&service.id).await;
        self.slots().remove(&service.id);
        self.changed();
        Ok(())
    }
}
