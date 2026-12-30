use std::{sync::Arc, time::Duration};

use nessa_services_core::{Event, State};
use nessa_timer::clock;
use tokio::sync::{watch, Mutex};

use super::services::Parts;
use super::{Ending, Kept, KeptFailure, StoreProblem};
use crate::domain::{Actor, Entry, Service, ServiceId, What};

const LOOK_AT_PORT: Duration = Duration::from_secs(1);
const LOOK_AT_LOG: Duration = Duration::from_secs(5);
const TRY_AGAIN: Duration = Duration::from_secs(1);
const TRY_AGAIN_AT_MOST: Duration = Duration::from_secs(30);

pub(super) struct Slot {
    service: watch::Sender<Service>,
    unwritten: Mutex<Vec<Entry>>,
}

pub(super) fn entry(service: &Service, by: Actor, what: What) -> Entry {
    Entry {
        by,
        chat: service.chat.clone(),
        name: service.name.clone(),
        run: Some(service.run.number()),
        what,
    }
}

async fn write(
    parts: &Parts,
    service: &Service,
    unwritten: &mut Vec<Entry>,
    asked: Option<Entry>,
) -> Result<(), StoreProblem> {
    let entries: Vec<_> = unwritten.iter().cloned().chain(asked).collect();
    if entries.is_empty() {
        return Ok(());
    }
    parts.store.put(service, entries).await?;
    unwritten.clear();
    Ok(())
}

impl Slot {
    pub(super) fn new(service: Service) -> Self {
        Self {
            service: watch::Sender::new(service),
            unwritten: Mutex::default(),
        }
    }

    pub(super) fn now(&self) -> Service {
        self.service.borrow().clone()
    }

    pub(super) fn watch(&self) -> watch::Receiver<Service> {
        self.service.subscribe()
    }

    pub(super) async fn begin(
        &self,
        parts: &Parts,
        service: Service,
        entry: Entry,
    ) -> Result<(), StoreProblem> {
        let mut unwritten = self.unwritten.lock().await;
        write(parts, &service, &mut unwritten, Some(entry)).await?;
        self.show(parts, service);
        Ok(())
    }

    pub(super) async fn remove(&self, parts: &Parts, entry: Entry) -> Result<(), StoreProblem> {
        let mut unwritten = self.unwritten.lock().await;
        let entries = unwritten.iter().cloned().chain([entry]).collect();
        parts.store.remove(&self.now().id, entries).await?;
        unwritten.clear();
        Ok(())
    }

    pub(super) async fn settle(&self, parts: &Parts) -> Result<(), StoreProblem> {
        let mut unwritten = self.unwritten.lock().await;
        write(parts, &self.now(), &mut unwritten, None).await
    }

    async fn settled(&self, parts: &Parts) {
        let mut wait = TRY_AGAIN;
        while self.settle(parts).await.is_err() {
            clock::sleep(wait).await;
            wait = (wait * 2).min(TRY_AGAIN_AT_MOST);
        }
    }

    fn show(&self, parts: &Parts, service: Service) {
        self.service.send_replace(service);
        parts.changed();
    }

    async fn came(
        &self,
        parts: &Parts,
        unwritten: &mut Vec<Entry>,
        service: Service,
        entry: Entry,
    ) {
        unwritten.push(entry);
        if let Err(problem) = write(parts, &service, unwritten, None).await {
            tracing::warn!(
                service = service.id.as_str(),
                run = service.run.number(),
                problem = %problem.0,
                "what became of a service could not be written down, and is tried again"
            );
        }
        self.show(parts, service);
    }

    pub(super) async fn apply(
        &self,
        parts: &Parts,
        number: u32,
        event: Event,
        first: Option<Entry>,
    ) -> Result<(), StoreProblem> {
        let mut unwritten = self.unwritten.lock().await;
        let mut service = self.now();
        let from = service.run.state();
        let Some(run) = service.run.after(number, event) else {
            return Ok(());
        };
        service.run = run;
        let to = run.state();
        match (event, first) {
            (Event::PortAnswers(_), _) => self.show(parts, service),
            (_, Some(first)) => {
                write(parts, &service, &mut unwritten, Some(first)).await?;
                self.show(parts, service);
            }
            _ => {
                let came = entry(&service, Actor::Itself, What::Came { from, to });
                self.came(parts, &mut unwritten, service, came).await;
            }
        }
        Ok(())
    }

    async fn told(&self, parts: &Parts, number: u32, event: Event) {
        let _ = self.apply(parts, number, event, None).await;
    }
}

pub(super) fn start(parts: Arc<Parts>, slot: Arc<Slot>) {
    tokio::spawn(async move {
        let service = slot.now();
        let number = service.run.number();
        if service.run.state().stop_wanted() {
            slot.told(&parts, number, Event::CouldNotStart).await;
            return slot.settled(&parts).await;
        }
        match parts.keeper.start(&service).await {
            Ok(kept) => {
                slot.told(&parts, number, Event::Started).await;
                watch_over(&parts, &slot, number, kept).await;
            }
            Err(why) => {
                tracing::warn!(
                    service = service.id.as_str(),
                    ?why,
                    "a service could not be started"
                );
                parts
                    .logs
                    .say(&service.id, number, &could_not_start(&why))
                    .await;
                slot.told(&parts, number, Event::CouldNotStart).await;
            }
        }
        slot.settled(&parts).await;
    });
}

fn could_not_start(why: &KeptFailure) -> String {
    match why {
        KeptFailure::Unsupported => "It could not start on this computer.".to_owned(),
        KeptFailure::Busy => {
            "It could not start: another Nessa still holds it. Try again.".to_owned()
        }
        KeptFailure::Failed(why) => format!("It could not start: {why}"),
    }
}

pub(super) fn take_back(parts: Arc<Parts>, slot: Arc<Slot>) {
    tokio::spawn(async move {
        let service = slot.now();
        let mut wait = TRY_AGAIN;
        let mut told = false;
        let kept = loop {
            match parts.keeper.take_back(&service.id).await {
                Ok(kept) => break kept,
                Err(KeptFailure::Busy) => {}
                Err(why) => {
                    if !told {
                        tracing::warn!(
                            service = service.id.as_str(),
                            ?why,
                            "a service could not be looked for, and is looked for again"
                        );
                    }
                    told = true;
                    wait = (wait * 2).min(TRY_AGAIN_AT_MOST);
                }
            }
            clock::sleep(wait).await;
        };
        let saved = saved_now(&parts, &service.id).await;
        let Some(saved) = saved else {
            end_unlisted(kept).await;
            parts.forget(&service.id);
            return;
        };
        if saved.run.state().is_over() {
            end_unlisted(kept).await;
            slot.show(&parts, saved);
            return;
        }
        let number = saved.run.number();
        if kept.is_none() {
            parts.logs.keep_within_limit(&service.id, number).await;
        }
        slot.came_back(&parts, saved, kept.is_some()).await;
        if let Some(kept) = kept {
            watch_over(&parts, &slot, number, kept).await;
        }
        slot.settled(&parts).await;
    });
}

async fn saved_now(parts: &Parts, id: &ServiceId) -> Option<Service> {
    let mut wait = TRY_AGAIN;
    loop {
        match parts.store.one(id).await {
            Ok(saved) => return saved,
            Err(problem) => tracing::warn!(
                service = id.as_str(),
                problem = %problem.0,
                "a service that was taken back could not be read, and is read again"
            ),
        }
        clock::sleep(wait).await;
        wait = (wait * 2).min(TRY_AGAIN_AT_MOST);
    }
}

async fn end_unlisted(kept: Option<Box<dyn Kept>>) {
    let Some(mut kept) = kept else { return };
    while kept.end().await == Ending::StillRuns {
        clock::sleep(TRY_AGAIN_AT_MOST).await;
    }
}

impl Slot {
    async fn came_back(&self, parts: &Parts, saved: Service, still_runs: bool) {
        let mut unwritten = self.unwritten.lock().await;
        let mut service = saved;
        let joined = self.now().run.joined(service.run);
        let from = joined.state();
        service.run = joined.taken_back(still_runs);
        let to = service.run.state();
        let came = entry(&service, Actor::GatewayCameBack, What::Came { from, to });
        self.came(parts, &mut unwritten, service, came).await;
    }
}

async fn watch_over(parts: &Parts, slot: &Slot, number: u32, mut kept: Box<dyn Kept>) {
    let service = slot.now();
    let mut seen = slot.watch();
    let mut look_at_port = clock::interval(LOOK_AT_PORT);
    let mut look_at_log = clock::interval(LOOK_AT_LOG);
    let left_over = loop {
        if seen.borrow_and_update().run.state() == State::Stopping {
            match kept.end().await {
                Ending::Gone { left_over } => break left_over,
                Ending::StillRuns => slot.told(parts, number, Event::DidNotEnd).await,
            }
            continue;
        }
        tokio::select! {
            left_over = kept.exited() => break left_over,
            changed = seen.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = look_at_port.tick(), if service.port.is_some() => {
                if let Some(port) = service.port {
                    let answers = parts.ports.answers(port).await;
                    slot.told(parts, number, Event::PortAnswers(answers)).await;
                }
            }
            _ = look_at_log.tick() => {
                parts.logs.keep_within_limit(&service.id, number).await;
                let _ = slot.settle(parts).await;
            }
        }
    };
    parts.logs.keep_within_limit(&service.id, number).await;
    slot.told(parts, number, Event::Gone { left_over }).await;
}
