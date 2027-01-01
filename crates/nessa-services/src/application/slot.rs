use nessa_services_core::Event;
use nessa_timer::clock;
use tokio::sync::{watch, Mutex};

use super::services::{NotDone, Parts};
use super::StoreProblem;
use crate::domain::{Actor, Entry, Service, What};

pub(super) struct Slot {
    service: watch::Sender<Service>,
    unwritten: Mutex<Vec<Entry>>,
    session: watch::Sender<Option<u32>>,
}

pub(super) fn entry(service: &Service, by: Actor, what: What) -> Entry {
    Entry {
        at: clock::wall_now(),
        by,
        service: Some(service.id.clone()),
        chat: service.chat.clone(),
        name: service.name.clone(),
        run: Some(service.run.number()),
        what,
    }
}

impl Slot {
    pub(super) fn new(service: Service) -> Self {
        Self {
            service: watch::Sender::new(service),
            unwritten: Mutex::default(),
            session: watch::Sender::default(),
        }
    }

    pub(super) fn session(&self) -> Option<u32> {
        *self.session.borrow()
    }

    pub(super) fn runs_in(&self, session: Option<u32>) {
        self.session.send_replace(session);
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

    async fn save(
        &self,
        parts: &Parts,
        unwritten: &mut Vec<Entry>,
        service: &Service,
        asked: Entry,
    ) -> Result<(), NotDone> {
        let entries = unwritten.iter().cloned().chain([asked]).collect();
        let saved = parts.store.put(service, entries).await;
        saved.map_err(|_| NotDone::NotRecorded)?;
        unwritten.clear();
        Ok(())
    }

    async fn catch_up(
        &self,
        parts: &Parts,
        unwritten: &mut Vec<Entry>,
    ) -> Result<(), StoreProblem> {
        if !unwritten.is_empty() {
            parts.store.put(&self.now(), unwritten.clone()).await?;
            unwritten.clear();
        }
        Ok(())
    }

    pub(super) async fn settle(&self, parts: &Parts) -> Result<(), StoreProblem> {
        let mut unwritten = self.unwritten.lock().await;
        self.catch_up(parts, &mut unwritten).await
    }

    pub(super) async fn begin(
        &self,
        parts: &Parts,
        service: Service,
        entry: Entry,
    ) -> Result<(), NotDone> {
        let mut unwritten = self.unwritten.lock().await;
        self.save(parts, &mut unwritten, &service, entry).await?;
        self.show(parts, service);
        Ok(())
    }

    pub(super) async fn ask_stop(&self, parts: &Parts, by: Actor) -> Result<Service, NotDone> {
        let mut unwritten = self.unwritten.lock().await;
        let mut service = self.now();
        let Some(run) = service.run.after(service.run.number(), Event::StopAsked) else {
            return Ok(service);
        };
        let asked = entry(&service, by, What::StopAsked);
        service.run = run;
        self.save(parts, &mut unwritten, &service, asked).await?;
        self.show(parts, service.clone());
        Ok(service)
    }

    pub(super) async fn remove(&self, parts: &Parts, by: Actor) -> Result<(), NotDone> {
        let mut unwritten = self.unwritten.lock().await;
        let service = self.now();
        if !service.run.state().is_over() {
            return Err(NotDone::StillRuns);
        }
        let removed = entry(&service, by, What::Removed);
        let entries = unwritten.iter().cloned().chain([removed]).collect();
        let gone = parts.store.remove(&service.id, entries).await;
        gone.map_err(|_| NotDone::NotRecorded)?;
        unwritten.clear();
        Ok(())
    }

    pub(super) async fn refused(&self, parts: &Parts, entry: Entry) {
        let mut unwritten = self.unwritten.lock().await;
        let noted = match self.catch_up(parts, &mut unwritten).await {
            Ok(()) => parts.store.note(entry).await,
            Err(problem) => Err(problem),
        };
        if let Err(problem) = noted {
            tracing::warn!(problem = %problem.0, "a refusal could not be written down");
        }
    }

    async fn came(
        &self,
        parts: &Parts,
        unwritten: &mut Vec<Entry>,
        service: Service,
        entry: Entry,
    ) {
        unwritten.push(entry);
        self.show(parts, service);
        if let Err(problem) = self.catch_up(parts, unwritten).await {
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
        let mut unwritten = self.unwritten.lock().await;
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
        self.came(parts, &mut unwritten, service, came).await;
    }

    pub(super) async fn came_back(&self, parts: &Parts, still_runs: bool) {
        let mut unwritten = self.unwritten.lock().await;
        let mut service = self.now();
        let from = service.run.state();
        service.run = service.run.taken_back(still_runs);
        let to = service.run.state();
        let came = entry(&service, Actor::GatewayCameBack, What::Came { from, to });
        self.came(parts, &mut unwritten, service, came).await;
    }
}
