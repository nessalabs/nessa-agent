use std::{sync::Arc, time::Duration};

use nessa_services_core::{Event, State};
use nessa_timer::clock;

use super::services::Parts;
use super::slot::{Back, Slot};
use super::{Ending, Kept, KeptFailure};
use crate::domain::ServiceId;

const LOOK_AT_PORT: Duration = Duration::from_secs(1);
const LOOK_AT_LOG: Duration = Duration::from_secs(5);
const TRY_AGAIN: Duration = Duration::from_secs(1);
const TRY_AGAIN_AT_MOST: Duration = Duration::from_secs(30);

async fn settled(parts: &Parts, slot: &Slot) {
    let mut wait = TRY_AGAIN;
    while slot.settle(parts).await.is_err() {
        clock::sleep(wait).await;
        wait = (wait * 2).min(TRY_AGAIN_AT_MOST);
    }
}

pub(super) fn start(parts: Arc<Parts>, slot: Arc<Slot>) {
    tokio::spawn(async move {
        let service = slot.now();
        let number = service.run.number();
        if service.run.state().stop_wanted() {
            slot.told(&parts, number, Event::CouldNotStart).await;
            return settled(&parts, &slot).await;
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
        settled(&parts, &slot).await;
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
        let mut kept = loop {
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
        let number = loop {
            match slot.came_back(&parts, kept.is_some()).await {
                Ok(Back::Goes { number }) => break number,
                Ok(Back::IsOver) => match kept.take() {
                    Some(kept) => end_unlisted(&service.id, kept).await,
                    None => return,
                },
                Err(problem) => {
                    tracing::warn!(
                        service = service.id.as_str(),
                        problem = %problem.0,
                        "a service that was taken back could not be read, and is read again"
                    );
                    clock::sleep(wait).await;
                    wait = (wait * 2).min(TRY_AGAIN_AT_MOST);
                }
            }
        };
        match kept {
            Some(kept) => watch_over(&parts, &slot, number, kept).await,
            None => parts.logs.keep_within_limit(&service.id, number).await,
        }
        settled(&parts, &slot).await;
    });
}

async fn end_unlisted(service: &ServiceId, mut kept: Box<dyn Kept>) {
    tracing::warn!(
        service = service.as_str(),
        "a program ran for a service that is over, and is ended"
    );
    while kept.end().await == Ending::StillRuns {
        clock::sleep(TRY_AGAIN_AT_MOST).await;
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
