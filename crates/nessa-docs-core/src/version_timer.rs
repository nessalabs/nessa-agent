pub const VERSION_AFTER_MS: u64 = 5 * 60 * 1000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct VersionTimer {
    first_change_ms: Option<u64>,
}

impl VersionTimer {
    pub fn since(first_change_ms: Option<u64>) -> Self {
        Self { first_change_ms }
    }

    pub fn changed(&mut self, now_ms: u64) {
        self.first_change_ms.get_or_insert(now_ms);
    }

    pub fn versioned(&mut self) {
        self.first_change_ms = None;
    }

    pub fn is_due(&self, now_ms: u64) -> bool {
        self.first_change_ms
            .is_some_and(|first| now_ms.saturating_sub(first) >= VERSION_AFTER_MS)
    }
}
