use super::carrier::Carried;
use super::page_side::Kept;
use crate::domain::{Rest, Then};
use nessa_telemetry::{Fact, Run};
use std::future::Future;
use std::sync::{Mutex, PoisonError};
use tokio::sync::{oneshot, watch};

pub(super) struct Asker {
    answer: oneshot::Sender<Result<(), Then>>,
    run: Option<Run>,
}

impl Asker {
    pub(super) fn here(answer: oneshot::Sender<Result<(), Then>>) -> Self {
        Self {
            answer,
            run: Run::current(),
        }
    }
}

pub(super) async fn answering<T>(
    askers: &mut Vec<Asker>,
    work: impl Future<Output = Kept<T>>,
) -> Kept<T> {
    let run = askers.iter().rev().find_map(|asker| asker.run.clone());
    let done = match run {
        Some(run) => run.carry(work).await,
        None => work.await,
    };
    let answer = done.as_ref().map(|_| ()).map_err(|then| *then);
    for asker in askers.drain(..) {
        let _gone = asker.answer.send(answer);
    }
    done
}

pub(super) struct Status {
    page: String,
    shown: watch::Sender<Carried>,
    told: Mutex<Option<Carried>>,
}

impl Status {
    pub(super) fn new(page: &str) -> (Self, watch::Receiver<Carried>) {
        let (shown, status) = watch::channel(Carried::Away);
        let status_of = Self {
            page: page.to_owned(),
            shown,
            told: Mutex::default(),
        };
        (status_of, status)
    }

    pub(super) fn is_now(&self, now: Carried) {
        self.shown.send_replace(now);
        let Some(fact) = fact(now) else {
            return;
        };
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.replace(now) != Some(now) {
            Run::here().raise(fact.id("page", &self.page));
        }
    }
}

fn fact(now: Carried) -> Option<Fact> {
    Some(match now {
        Carried::Behind => return None,
        Carried::InStep => Fact::new("shared_page.in_step"),
        Carried::Away => Fact::new("shared_page.connection_ended"),
        Carried::SignedOut => {
            Fact::new("shared_page.not_carried").word("cause", "sign_in_required")
        }
        Carried::Resting(rest) => {
            Fact::new("shared_page.not_carried").word("cause", rest_text(rest))
        }
    })
}

const fn rest_text(rest: Rest) -> &'static str {
    match rest {
        Rest::Stopped => "stopped",
        Rest::Removed => "removed",
        Rest::Paused => "paused",
        Rest::LimitReached => "limit_reached",
        Rest::NotAllowed => "not_allowed",
        Rest::NotFound => "not_found",
        Rest::TooLarge => "too_large",
        Rest::NotMoved => "content_not_moved",
        Rest::Refused => "refused",
    }
}
