use std::{sync::Arc, time::Duration};

use nessa_services_core::{Event, State};
use nessa_timer::clock;
use tokio::sync::{watch, Mutex};

use super::services::Parts;
use super::{Ending, Kept, KeptFailure, StoreProblem};
use crate::domain::{Actor, Entry, Service, What};

const LOOK_AT_PORT: Duration = Duration::from_secs(1);
const LOOK_AT_LOG: Duration = Duration::from_secs(5);
const TRY_AGAIN: Duration = Duration::from_secs(1);
const TRY_AGAIN_AT_MOST: Duration = Duration::from_secs(30);

pub(super) struct Slot {
    service: watch::Sender<Service>,
    steps: Mutex<()>,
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

impl Slot {
    pub(super) fn new(service: Service) -> Self {
        Self {
            service: watch::Sender::new(service),
            steps: Mutex::new(()),
        }
    }

    pub(super) fn now(&self) -> Service {
        self.service.borrow().clone()
    }

    pub(super) fn watch(&self) -> watch::Receiver<Service> {
        self.service.subscribe()
    }

    pub(super) fn replace(&self, service: Service) {
        self.service.send_replace(service);
    }

    pub(super) async fn apply(
        &self,
        parts: &Parts,
        number: u32,
        event: Event,
        first: Option<Entry>,
    ) -> Result<(), StoreProblem> {
        let _one = self.steps.lock().await;
        let mut service = self.now();
        let from = service.run.state();
        let Some(run) = service.run.after(number, event) else {
            return Ok(());
        };
        service.run = run;
        let asked = first.is_some();
        let what = What::Came {
            from,
            to: run.state(),
        };
        let written = match (event, first) {
            (Event::PortAnswers(_), _) => None,
            (_, Some(first)) => Some(first),
            _ => Some(entry(&service, Actor::Itself, what)),
        };
        if let Some(written) = written {
            let put = parts.store.put(&service, Some(written)).await;
            if asked {
                put?;
            } else if let Err(problem) = put {
                tracing::warn!(
                    service = service.id.as_str(),
                    run = number,
                    problem = %problem.0,
                    "what became of a service could not be written down"
                );
            }
        }
        self.replace(service);
        parts.changed();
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
            return slot.told(&parts, number, Event::CouldNotStart).await;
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
        slot.came_back(&parts, kept.is_some()).await;
        if let Some(kept) = kept {
            watch_over(&parts, &slot, service.run.number(), kept).await;
        }
    });
}

impl Slot {
    async fn came_back(&self, parts: &Parts, still_runs: bool) {
        let _one = self.steps.lock().await;
        let mut service = self.now();
        let from = service.run.state();
        service.run = service.run.taken_back(still_runs);
        let what = What::Came {
            from,
            to: service.run.state(),
        };
        let written = entry(&service, Actor::GatewayCameBack, what);
        if let Err(problem) = parts.store.put(&service, Some(written)).await {
            tracing::warn!(
                service = service.id.as_str(),
                problem = %problem.0,
                "a service that was taken back could not be written down"
            );
        }
        self.replace(service);
        parts.changed();
    }
}

async fn watch_over(parts: &Parts, slot: &Slot, number: u32, mut kept: Box<dyn Kept>) {
    let service = slot.now();
    let mut seen = slot.watch();
    let mut look_at_port = clock::interval(LOOK_AT_PORT);
    let mut look_at_log = clock::interval(LOOK_AT_LOG);
    loop {
        if seen.borrow_and_update().run.state() == State::Stopping {
            match kept.end().await {
                Ending::Gone { left_over } => {
                    return slot.told(parts, number, Event::Gone { left_over }).await;
                }
                Ending::StillRuns => slot.told(parts, number, Event::DidNotEnd).await,
            }
            continue;
        }
        tokio::select! {
            left_over = kept.exited() => {
                return slot.told(parts, number, Event::Gone { left_over }).await;
            }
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
            }
        }
    }
}
