pub const PINGS_EVERY_MS: u64 = 25_000;
pub const ANSWERS_A_PING_WITHIN_MS: u64 = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Ping,
    Listen { ms: u64 },
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heartbeat {
    pinged_ms: u64,
    silent_since_ms: Option<u64>,
}

impl Heartbeat {
    pub const fn opened(now_ms: u64) -> Self {
        Self {
            pinged_ms: now_ms,
            silent_since_ms: None,
        }
    }

    pub const fn at(self, now_ms: u64, more_for_what_was_sent_ms: u64) -> Beat {
        let (since_ms, lasts_ms, then) = match self.silent_since_ms {
            None => (self.pinged_ms, PINGS_EVERY_MS, Beat::Ping),
            Some(since_ms) => (
                since_ms,
                ANSWERS_A_PING_WITHIN_MS.saturating_add(more_for_what_was_sent_ms),
                Beat::Gone,
            ),
        };
        match lasts_ms.saturating_sub(now_ms.saturating_sub(since_ms)) {
            0 => then,
            ms => Beat::Listen { ms },
        }
    }

    #[must_use]
    pub const fn pinged(self, now_ms: u64) -> Self {
        Self {
            pinged_ms: now_ms,
            silent_since_ms: Some(now_ms),
        }
    }

    #[must_use]
    pub const fn heard(self, now_ms: u64) -> Self {
        Self {
            silent_since_ms: match self.silent_since_ms {
                None => None,
                Some(_) => Some(now_ms),
            },
            ..self
        }
    }

    #[must_use]
    pub const fn answered(self) -> Self {
        Self {
            silent_since_ms: None,
            ..self
        }
    }

    #[cfg(kani)]
    pub(crate) fn any() -> Self {
        Self {
            pinged_ms: kani::any(),
            silent_since_ms: kani::any(),
        }
    }
}
