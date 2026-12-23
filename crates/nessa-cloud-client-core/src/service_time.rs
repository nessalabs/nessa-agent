#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServiceTime {
    ahead_ms: i64,
}

impl ServiceTime {
    #[must_use]
    pub const fn learned(service_ms: u64, device_ms: u64) -> Self {
        let ahead = service_ms as i128 - device_ms as i128;
        Self {
            ahead_ms: if ahead > i64::MAX as i128 {
                i64::MAX
            } else if ahead < i64::MIN as i128 {
                i64::MIN
            } else {
                ahead as i64
            },
        }
    }

    #[must_use]
    pub const fn from_ahead_ms(ahead_ms: i64) -> Self {
        Self { ahead_ms }
    }

    #[must_use]
    pub const fn ahead_ms(self) -> i64 {
        self.ahead_ms
    }

    #[must_use]
    pub const fn at(self, device_ms: u64) -> u64 {
        device_ms.saturating_add_signed(self.ahead_ms)
    }
}
