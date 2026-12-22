use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Refuse,
    LoseAnswer,
    ArriveLate,
    Malformed,
    HangBefore,
    HangAfter,
}

#[derive(Default)]
struct Plan {
    calls: usize,
    at: Option<(usize, Fault)>,
    always: Option<Fault>,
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
            plan.always
                .or_else(|| plan.at.filter(|at| at.0 == call).map(|at| at.1))
        };
        if fault == Some(Fault::HangBefore) {
            std::future::pending::<()>().await;
        }
        fault
    }

    fn lock(&self) -> MutexGuard<'_, Plan> {
        self.plan.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
