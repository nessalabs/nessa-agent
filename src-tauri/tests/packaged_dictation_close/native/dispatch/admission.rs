use std::sync::Mutex;
use std::time::Instant;

enum Claim {
    Queued,
    Admitted,
    Cancelled,
}

pub(crate) struct Admission {
    deadline: Instant,
    claim: Mutex<Claim>,
}

impl Admission {
    pub(crate) fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            claim: Mutex::new(Claim::Queued),
        }
    }

    pub(crate) fn deadline(&self) -> Instant {
        self.deadline
    }

    pub(crate) fn enter(&self, now: impl FnOnce() -> Instant) -> Result<bool, &'static str> {
        let mut claim = self
            .claim
            .lock()
            .map_err(|_| "native dispatch admission lock poisoned")?;
        if !matches!(*claim, Claim::Queued) || now() >= self.deadline {
            return Ok(false);
        }
        *claim = Claim::Admitted;
        Ok(true)
    }

    pub(crate) fn cancel_wait(&self) -> bool {
        let Ok(mut claim) = self.claim.lock() else {
            return false;
        };
        if !matches!(*claim, Claim::Queued) {
            return false;
        }
        *claim = Claim::Cancelled;
        true
    }
}
