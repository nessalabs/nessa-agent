use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Refuse,
    LoseAnswer,
    ArriveLate,
    Malformed,
    HangBefore,
    HangAfter,
    Slow(Duration),
}

#[derive(Default)]
struct Plan {
    calls: usize,
    at: Option<(usize, Fault)>,
    always: Option<Fault>,
    from: Option<(usize, Fault)>,
    next: Option<(usize, Fault)>,
}

#[derive(Clone, Default)]
pub struct Faults {
    plan: Arc<Mutex<Plan>>,
}

impl Faults {
    pub fn break_call(&self, nth: usize, fault: Fault) {
        *self.lock() = Plan {
            at: Some((nth, fault)),
            ..Plan::default()
        };
    }

    pub fn break_next(&self, count: usize, fault: Fault) {
        self.lock().next = Some((count, fault));
    }

    pub fn break_from(&self, nth: usize, fault: Fault) {
        *self.lock() = Plan {
            from: Some((nth, fault)),
            ..Plan::default()
        };
    }

    pub fn always(&self, fault: Fault) {
        self.lock().always = Some(fault);
    }

    pub fn heal(&self) {
        *self.lock() = Plan::default();
    }

    pub fn calls(&self) -> usize {
        self.lock().calls
    }

    pub(super) async fn next(&self) -> Option<Fault> {
        let fault = {
            let mut plan = self.lock();
            let call = plan.calls;
            plan.calls += 1;
            let next = plan.next.filter(|next| next.0 > 0);
            plan.next = next.map(|(count, fault)| (count - 1, fault));
            plan.always
                .or_else(|| next.map(|next| next.1))
                .or_else(|| plan.from.filter(|from| from.0 <= call).map(|from| from.1))
                .or_else(|| plan.at.filter(|at| at.0 == call).map(|at| at.1))
        };
        match fault {
            Some(Fault::HangBefore) => std::future::pending().await,
            Some(Fault::Slow(wait)) => {
                nessa_timer::clock::sleep(wait).await;
                None
            }
            fault => fault,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Plan> {
        self.plan.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
