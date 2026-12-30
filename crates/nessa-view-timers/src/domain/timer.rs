pub const UNDO_WINDOW_MS: u64 = 10 * 60 * 1_000;
pub const RING_UP_MS: u64 = 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Length(u64);

impl Length {
    pub const LEAST_MS: u64 = 1_000;
    pub const MOST_MS: u64 = 24 * 60 * 60 * 1_000;

    pub fn new(ms: u64) -> Option<Self> {
        (Self::LEAST_MS..=Self::MOST_MS)
            .contains(&ms)
            .then_some(Self(ms))
    }

    pub fn ms(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    Running { ends_at: u64 },
    Paused { left: u64 },
    Cancelled { left: u64, at: u64 },
    Finished { due: u64, rang_at: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Pause,
    Resume,
    Cancel,
    Undo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub revision: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rung {
    pub due: u64,
    pub at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timer {
    length: Length,
    revision: u32,
    standing: Standing,
    chat_went_on: bool,
}

impl Timer {
    pub fn start(length: Length, now: u64) -> Self {
        Self {
            length,
            revision: 1,
            standing: Standing::Running {
                ends_at: now.saturating_add(length.ms()),
            },
            chat_went_on: false,
        }
    }

    pub fn read(
        length: Length,
        revision: u32,
        standing: Standing,
        chat_went_on: bool,
    ) -> Option<Self> {
        let whole = match standing {
            Standing::Running { .. } => true,
            Standing::Paused { left } | Standing::Cancelled { left, .. } => {
                (1..=length.ms()).contains(&left)
            }
            Standing::Finished { due, rang_at } => rang_at >= due,
        };
        (whole && revision > 0).then_some(Self {
            length,
            revision,
            standing,
            chat_went_on,
        })
    }

    pub fn length(&self) -> Length {
        self.length
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    pub fn alarm(&self) -> Option<u64> {
        match self.standing {
            Standing::Running { ends_at } => Some(ends_at),
            _ => None,
        }
    }

    pub fn undo_until(&self) -> Option<u64> {
        match self.standing {
            Standing::Cancelled { at, .. } if !self.chat_went_on => {
                Some(at.saturating_add(UNDO_WINDOW_MS))
            }
            _ => None,
        }
    }

    pub fn ring_until(&self) -> Option<u64> {
        match self.standing {
            Standing::Finished { rang_at, .. } if !self.chat_went_on => {
                Some(rang_at.saturating_add(RING_UP_MS))
            }
            _ => None,
        }
    }

    pub fn has_chat_gone_on(&self) -> bool {
        self.chat_went_on
    }

    pub fn pressed(&self, control: Control, seen: u32, now: u64) -> Result<Self, Changed> {
        let refused = Changed {
            revision: self.revision,
        };
        if seen != self.revision {
            return Err(refused);
        }
        let standing = match (control, self.standing) {
            (Control::Pause, Standing::Running { ends_at }) if now < ends_at => Standing::Paused {
                left: self.left_until(ends_at, now),
            },
            (Control::Cancel, Standing::Running { ends_at }) if now < ends_at => {
                Standing::Cancelled {
                    left: self.left_until(ends_at, now),
                    at: now,
                }
            }
            (Control::Cancel, Standing::Paused { left }) => Standing::Cancelled { left, at: now },
            (Control::Resume, Standing::Paused { left }) => Standing::Running {
                ends_at: now.saturating_add(left),
            },
            (Control::Undo, Standing::Cancelled { left, .. })
                if self.undo_until().is_some_and(|until| now <= until) =>
            {
                Standing::Running {
                    ends_at: now.saturating_add(left),
                }
            }
            _ => return Err(refused),
        };
        Ok(self.moved_to(standing))
    }

    pub fn came_due(&self, now: u64) -> Option<(Self, Rung)> {
        let due = self.alarm().filter(|due| now >= *due)?;
        let finished = self.moved_to(Standing::Finished { due, rang_at: now });
        Some((finished, Rung { due, at: now }))
    }

    pub fn chat_went_on(&self) -> Self {
        let closes = matches!(
            self.standing,
            Standing::Cancelled { .. } | Standing::Finished { .. }
        );
        Self {
            chat_went_on: self.chat_went_on || closes,
            ..*self
        }
    }

    fn left_until(&self, ends_at: u64, now: u64) -> u64 {
        ends_at.saturating_sub(now).min(self.length.ms())
    }

    fn moved_to(&self, standing: Standing) -> Self {
        Self {
            length: self.length,
            revision: self.revision.saturating_add(1),
            standing,
            chat_went_on: false,
        }
    }
}

#[cfg(test)]
#[path = "timer_tests.rs"]
mod tests;
