use nessa_services_core::{Event, Run};
use nessa_timer::clock;
use tokio::sync::{watch, Mutex};

use super::services::{NotDone, Parts};
use super::{Saved, StoreProblem};
use crate::domain::{Actor, Entry, Service, What};

struct Record {
    saved: Option<Run>,
    unwritten: Vec<Entry>,
}

pub(super) struct Slot {
    service: watch::Sender<Service>,
    record: Mutex<Record>,
}

pub(super) enum Back {
    Goes { number: u32 },
    IsOver,
}

pub(super) fn entry(service: &Service, by: Actor, what: What) -> Entry {
    Entry {
        at: clock::wall_now(),
        by,
        chat: service.chat.clone(),
        name: service.name.clone(),
        run: Some(service.run.number()),
        what,
    }
}

impl Slot {
    pub(super) fn saved(service: Service) -> Self {
        let saved = Some(service.run);
        Self::with(service, saved)
    }

    pub(super) fn new(service: Service) -> Self {
        Self::with(service, None)
    }

    fn with(service: Service, saved: Option<Run>) -> Self {
        Self {
            service: watch::Sender::new(service),
            record: Mutex::new(Record {
                saved,
                unwritten: Vec::new(),
            }),
        }
    }

    pub(super) fn now(&self) -> Service {
        self.service.borrow().clone()
    }

    pub(super) fn watch(&self) -> watch::Receiver<Service> {
        self.service.subscribe()
    }

    fn show(&self, parts: &Parts, service: Service) {
        self.service.send_replace(service);
        parts.changed();
    }

    fn overtaken(
        &self,
        parts: &Parts,
        record: &mut Record,
        row: Option<Service>,
    ) -> Result<(), NotDone> {
        let known = self.now();
        let Some(row) = row else {
            record.unwritten.clear();
            parts.forget(&known.id);
            return Err(NotDone::NoSuchService);
        };
        let run = known.run.overtaken_by(row.run);
        if run.number() != known.run.number() || row.run.state().is_over() {
            record.unwritten.clear();
        }
        record.saved = Some(row.run);
        self.show(parts, Service { run, ..row });
        Ok(())
    }

    async fn save(
        &self,
        parts: &Parts,
        record: &mut Record,
        service: &Service,
        asked: Option<Entry>,
    ) -> Result<Saved, StoreProblem> {
        let entries = record.unwritten.iter().cloned().chain(asked).collect();
        let saved = parts.store.put(record.saved, service, entries).await?;
        if saved == Saved::Now {
            record.saved = Some(service.run);
            record.unwritten.clear();
        }
        Ok(saved)
    }

    async fn catch_up(&self, parts: &Parts, record: &mut Record) -> Result<(), StoreProblem> {
        while !record.unwritten.is_empty() {
            if let Saved::Overtaken(row) = self.save(parts, record, &self.now(), None).await? {
                let _ = self.overtaken(parts, record, row);
            }
        }
        Ok(())
    }

    pub(super) async fn settle(&self, parts: &Parts) -> Result<(), StoreProblem> {
        let mut record = self.record.lock().await;
        self.catch_up(parts, &mut record).await
    }

    pub(super) async fn begin(
        &self,
        parts: &Parts,
        service: Service,
        entry: Entry,
    ) -> Result<(), NotDone> {
        let mut record = self.record.lock().await;
        let saved = self.save(parts, &mut record, &service, Some(entry)).await;
        match saved.map_err(|_| NotDone::NotRecorded)? {
            Saved::Now => {
                self.show(parts, service);
                Ok(())
            }
            Saved::Overtaken(row) => {
                self.overtaken(parts, &mut record, row)?;
                Err(NotDone::Unavailable)
            }
        }
    }

    pub(super) async fn ask_stop(&self, parts: &Parts, by: Actor) -> Result<Service, NotDone> {
        let mut record = self.record.lock().await;
        loop {
            let mut service = self.now();
            let Some(run) = service.run.after(service.run.number(), Event::StopAsked) else {
                return Ok(service);
            };
            let asked = entry(&service, by.clone(), What::StopAsked);
            service.run = run;
            let saved = self.save(parts, &mut record, &service, Some(asked)).await;
            match saved.map_err(|_| NotDone::NotRecorded)? {
                Saved::Now => {
                    self.show(parts, service.clone());
                    return Ok(service);
                }
                Saved::Overtaken(row) => self.overtaken(parts, &mut record, row)?,
            }
        }
    }

    pub(super) async fn remove(&self, parts: &Parts, by: Actor) -> Result<(), NotDone> {
        let mut record = self.record.lock().await;
        loop {
            let service = self.now();
            if !service.run.state().is_over() {
                return Err(NotDone::StillRuns);
            }
            let removed = entry(&service, by.clone(), What::Removed);
            let entries = record.unwritten.iter().cloned().chain([removed]).collect();
            let seen = record.saved.unwrap_or(service.run);
            let saved = parts.store.remove(seen, &service.id, entries).await;
            match saved.map_err(|_| NotDone::NotRecorded)? {
                Saved::Now => {
                    record.unwritten.clear();
                    return Ok(());
                }
                Saved::Overtaken(row) => self.overtaken(parts, &mut record, row)?,
            }
        }
    }

    pub(super) async fn refused(&self, parts: &Parts, entry: Entry) {
        let mut record = self.record.lock().await;
        let noted = match self.catch_up(parts, &mut record).await {
            Ok(()) => parts.store.note(entry).await,
            Err(problem) => Err(problem),
        };
        if let Err(problem) = noted {
            tracing::warn!(problem = %problem.0, "a refusal could not be written down");
        }
    }

    async fn came(&self, parts: &Parts, record: &mut Record, service: Service, entry: Entry) {
        record.unwritten.push(entry);
        self.show(parts, service);
        if let Err(problem) = self.catch_up(parts, record).await {
            let service = self.now();
            tracing::warn!(
                service = service.id.as_str(),
                run = service.run.number(),
                problem = %problem.0,
                "what became of a service could not be written down, and is tried again"
            );
        }
    }

    pub(super) async fn told(&self, parts: &Parts, number: u32, event: Event) {
        let mut record = self.record.lock().await;
        let mut service = self.now();
        let from = service.run.state();
        let Some(run) = service.run.after(number, event) else {
            return;
        };
        service.run = run;
        if matches!(event, Event::PortAnswers(_)) {
            return self.show(parts, service);
        }
        let to = run.state();
        let came = entry(&service, Actor::Itself, What::Came { from, to });
        self.came(parts, &mut record, service, came).await;
    }

    pub(super) async fn came_back(
        &self,
        parts: &Parts,
        still_runs: bool,
    ) -> Result<Back, StoreProblem> {
        let mut record = self.record.lock().await;
        let Some(mut service) = parts.store.one(&self.now().id).await? else {
            let _ = self.overtaken(parts, &mut record, None);
            return Ok(Back::IsOver);
        };
        record.saved = Some(service.run);
        let from = service.run.state();
        if from.is_over() {
            self.show(parts, service);
            return Ok(Back::IsOver);
        }
        service.run = service.run.taken_back(still_runs);
        let (number, to) = (service.run.number(), service.run.state());
        let came = entry(&service, Actor::GatewayCameBack, What::Came { from, to });
        self.came(parts, &mut record, service, came).await;
        Ok(Back::Goes { number })
    }
}
