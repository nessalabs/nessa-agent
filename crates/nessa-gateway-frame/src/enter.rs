use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::BoxFuture;
use futures_util::FutureExt;
use nessa_gateway_frame_core::{happened, Does, Failed, Happened};
use nessa_product_values::{ErrorCode, ProductLane, SharedRefusal};
use nessa_timer::clock;
use serde_json::Value;
use tokio::sync::oneshot::{self, Receiver};
use tokio::task::AbortHandle;

use crate::caller::{Caller, Connected};
use crate::end::{How, Record};
use crate::lanes::{LaneFull, Lanes, Place};
use crate::ports::{Ends, Gate, Refusal, Wire};
use crate::routes::{Route, Routes, Unreadable, Worked};

const WORK_LOST: &str = "internal_error";
const REQUEST_ID_BYTES: usize = 256;

pub struct Request {
    route: Route,
    connected: Connected,
    params: Value,
    waiting: Waiting,
}

impl Request {
    pub fn lane(&self) -> ProductLane {
        self.route.lane
    }

    pub fn holding(self, place: Place) -> Admitted {
        Admitted {
            request: self,
            place,
        }
    }
}

pub struct Admitted {
    request: Request,
    place: Place,
}

pub struct WayIn<W> {
    routes: Routes,
    wire: W,
}

impl<W: Wire> WayIn<W> {
    pub fn new(routes: Routes, wire: W) -> Self {
        Self { routes, wire }
    }

    pub fn routes(&self) -> &Routes {
        &self.routes
    }

    pub fn request(
        &self,
        method: &str,
        frame: String,
        params: Value,
        connected: Connected,
        ends: Arc<dyn Ends>,
    ) -> Option<Request> {
        let route = self.routes.find(method)?.clone();
        let named = ["requestId", "ofRequestId"]
            .iter()
            .find_map(|name| params.get(name))
            .and_then(Value::as_str)
            .filter(|id| id.len() <= REQUEST_ID_BYTES)
            .map(str::to_owned);
        let record = Record::new(route.name, frame, named, connected.session.clone(), ends);
        Some(Request {
            waiting: Waiting::new(&route, record),
            route,
            connected,
            params,
        })
    }

    pub fn admit(&self, lanes: &Lanes, request: Request) -> Result<Admitted, W::Message> {
        match lanes.take(request.lane()) {
            Ok(place) => Ok(request.holding(place)),
            Err(LaneFull { limit_id }) => {
                let busy = SharedRefusal::Busy;
                let full = Finished::Failed {
                    how: How::LaneFull { limit_id },
                    failed: Failed::BeforeTheHandler,
                    code: busy.code(),
                    details: busy.details(),
                };
                Err(request.waiting.tell(full, &self.wire))
            }
        }
    }

    pub async fn answer(&self, admitted: Admitted, gate: &dyn Gate) -> W::Message {
        let Admitted { request, place } = admitted;
        let Request {
            route,
            connected,
            params,
            mut waiting,
        } = request;
        let frame = waiting.record.frame().to_owned();
        let deadline = route.answered_within.of(&params);
        let readied = AssertUnwindSafe(ready(&route, &frame, connected, params, gate))
            .catch_unwind()
            .await;
        let finished = match readied {
            Ok(Ok(work)) => waiting.work(work, place, deadline).await,
            Ok(Err(refused)) => refused,
            Err(_) => Finished::lost(How::Broke, Failed::BeforeTheHandler),
        };
        waiting.tell(finished, &self.wire)
    }
}

async fn ready(
    route: &Route,
    frame: &str,
    connected: Connected,
    params: Value,
    gate: &dyn Gate,
) -> Result<BoxFuture<'static, Worked>, Finished> {
    let allowed = gate
        .admit(&connected.session, route.name, frame, &params)
        .await
        .map_err(|refused| Finished::not_admitted(refused.code))?;
    let Some(start) = route.start.as_ref() else {
        return Err(Finished::not_admitted(SharedRefusal::NotSupported.code()));
    };
    let now = Connected {
        session: allowed.session,
        ..connected
    };
    start
        .start(
            Caller::new(now, allowed.admitted_as, frame.to_owned()),
            params,
        )
        .map_err(|Unreadable| Finished::not_admitted(SharedRefusal::InvalidRequest.code()))
}

enum Finished {
    Answered(Value),
    Failed {
        how: How,
        failed: Failed,
        code: &'static str,
        details: Option<Value>,
    },
}

impl From<Worked> for Finished {
    fn from(worked: Worked) -> Self {
        match worked {
            Worked::Answered(answer) => Self::Answered(answer),
            Worked::Refused(reason) => Self::Failed {
                how: How::Refused(reason.code),
                failed: Failed::Refused(reason.said),
                code: reason.code,
                details: reason.details,
            },
            Worked::Broke => Self::lost(How::Broke, Failed::Broke),
        }
    }
}

impl Finished {
    fn lost(how: How, failed: Failed) -> Self {
        Self::Failed {
            how,
            failed,
            code: WORK_LOST,
            details: None,
        }
    }

    fn not_admitted(code: &'static str) -> Self {
        Self::refused(code, Failed::BeforeTheHandler)
    }

    fn refused(code: &'static str, failed: Failed) -> Self {
        Self::Failed {
            how: How::Refused(code),
            failed,
            code,
            details: None,
        }
    }

    fn ending(&self, does: Does) -> (How, Option<Happened>) {
        match self {
            Self::Answered(_) => (How::Answered, None),
            Self::Failed { how, failed, .. } => (how.clone(), Some(happened(does, *failed))),
        }
    }

    fn message<W: Wire>(self, frame: &str, does: Does, wire: &W) -> (Self, W::Message) {
        match self {
            Self::Answered(answer) => match wire.answer(frame, &answer) {
                Some(message) => (Self::Answered(answer), message),
                None => {
                    let code = SharedRefusal::TooLarge.code();
                    Self::refused(code, Failed::AnswerDoesNotFit).message(frame, does, wire)
                }
            },
            Self::Failed {
                how,
                failed,
                code,
                details,
            } => {
                let refusal = Refusal {
                    code,
                    happened: happened(does, failed),
                    details: details.clone(),
                };
                let message = wire.refusal(frame, refusal);
                let told = Self::Failed {
                    how,
                    failed,
                    code,
                    details,
                };
                (told, message)
            }
        }
    }
}

struct Waiting {
    record: Record,
    does: Does,
    ends_with_caller: bool,
    work: Option<Work>,
    over: bool,
}

struct Work {
    task: AbortHandle,
    over: Receiver<()>,
    result: Arc<Mutex<Outcome>>,
}

enum Outcome {
    Awaited,
    Ended(Worked),
    RecordedByTheAnswer,
    RecordedByTheWork,
}

impl Waiting {
    fn new(route: &Route, record: Record) -> Self {
        Self {
            record,
            does: route.does,
            ends_with_caller: matches!(route.lane, ProductLane::AppCalls),
            work: None,
            over: false,
        }
    }

    fn tell<W: Wire>(mut self, finished: Finished, wire: &W) -> W::Message {
        let (frame, does) = (self.record.frame(), self.does);
        let made = AssertUnwindSafe(|| finished.message(frame, does, wire));
        match std::panic::catch_unwind(made) {
            Ok((finished, message)) => {
                self.end(&finished);
                message
            }
            Err(panic) => {
                let failed = match self.work {
                    None => Failed::BeforeTheHandler,
                    Some(_) => Failed::Broke,
                };
                self.end(&Finished::lost(How::Broke, failed));
                std::panic::resume_unwind(panic)
            }
        }
    }

    fn end(&mut self, finished: &Finished) {
        self.over = true;
        let (how, happened) = finished.ending(self.does);
        self.record.end(how, happened);
    }

    async fn work(
        &mut self,
        work: BoxFuture<'static, Worked>,
        place: Place,
        deadline: Duration,
    ) -> Finished {
        let work = self
            .work
            .insert(Work::spawn(work, place, self.record.clone(), self.does));
        let stopped = match clock::timeout(deadline, &mut work.over).await {
            Ok(_) => (How::Broke, Failed::Broke),
            Err(_) => (How::DeadlinePassed, Failed::DeadlinePassed),
        };
        self.stop_waiting()
            .unwrap_or_else(|| Finished::lost(stopped.0, stopped.1))
    }

    fn stop_waiting(&mut self) -> Option<Finished> {
        let work = self.work.as_ref()?;
        let ended = work.leave(Outcome::RecordedByTheAnswer);
        if ended.is_none() && self.ends_with_caller {
            work.task.abort();
        }
        ended
    }
}

impl Work {
    fn spawn(work: BoxFuture<'static, Worked>, place: Place, record: Record, does: Does) -> Self {
        let (tell, over) = oneshot::channel();
        let result = Arc::new(Mutex::new(Outcome::Awaited));
        let (outcome, carrier) = (result.clone(), record.clone());
        let in_its_place = async move {
            let _place = place;
            work.await
        };
        let task = tokio::spawn(carrier.carry(Box::pin(async move {
            let worked = AssertUnwindSafe(in_its_place)
                .catch_unwind()
                .await
                .unwrap_or(Worked::Broke);
            if let Some((worked, by_the_answer)) = end(&outcome, worked) {
                let (how, happened) = Finished::from(worked).ending(does);
                if by_the_answer {
                    record.end_late(how, happened);
                } else {
                    record.end(how, happened);
                }
            }
            let _ = tell.send(());
        })));
        Self {
            task: task.abort_handle(),
            over,
            result,
        }
    }

    fn leave(&self, recorded: Outcome) -> Option<Finished> {
        let mut outcome = held(&self.result);
        match std::mem::replace(&mut *outcome, recorded) {
            Outcome::Ended(worked) => {
                *outcome = Outcome::RecordedByTheAnswer;
                Some(worked.into())
            }
            _ => None,
        }
    }
}

fn end(outcome: &Mutex<Outcome>, worked: Worked) -> Option<(Worked, bool)> {
    let mut outcome = held(outcome);
    match *outcome {
        Outcome::RecordedByTheAnswer => Some((worked, true)),
        Outcome::RecordedByTheWork => Some((worked, false)),
        Outcome::Awaited | Outcome::Ended(_) => {
            *outcome = Outcome::Ended(worked);
            None
        }
    }
}

fn held(outcome: &Mutex<Outcome>) -> MutexGuard<'_, Outcome> {
    outcome.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if self.over {
            return;
        }
        let left = |failed| Finished::lost(How::CallerLeft, failed);
        let ended = match self.work.as_ref() {
            None => Some(left(Failed::BeforeTheHandler)),
            Some(_) if self.ends_with_caller => Some(
                self.stop_waiting()
                    .unwrap_or_else(|| left(Failed::CallerLeft)),
            ),
            Some(work) => work.leave(Outcome::RecordedByTheWork),
        };
        if let Some(finished) = ended {
            self.end(&finished);
        }
    }
}
