pub const UNDO_WINDOW_MS: u64 = 10 * 60 * 1_000;
pub const RING_UP_MS: u64 = 60 * 60 * 1_000;
pub const MORE_MS: u64 = 5 * 60 * 1_000;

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
    More,
    Done,
    Restart,
}

impl Control {
    pub const ALL: [Self; 7] = [
        Self::Pause,
        Self::Resume,
        Self::Cancel,
        Self::Undo,
        Self::More,
        Self::Done,
        Self::Restart,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Cancel => "cancel",
            Self::Undo => "undo",
            Self::More => "more",
            Self::Done => "done",
            Self::Restart => "restart",
        }
    }

    pub fn read(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|control| control.name() == name)
    }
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
    closed: bool,
}

impl Timer {
    pub fn start(length: Length, now: u64) -> Self {
        Self {
            length,
            revision: 1,
            standing: Standing::Running {
                ends_at: now.saturating_add(length.ms()),
            },
            closed: false,
        }
    }

    pub fn read(length: Length, revision: u32, standing: Standing, closed: bool) -> Option<Self> {
        let whole = match standing {
            Standing::Running { .. } => true,
            Standing::Paused { left } | Standing::Cancelled { left, .. } => {
                (1..=length.ms().max(MORE_MS)).contains(&left)
            }
            Standing::Finished { due, rang_at } => rang_at >= due,
        };
        (whole && revision > 0).then_some(Self {
            length,
            revision,
            standing,
            closed,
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
            Standing::Cancelled { at, .. } if !self.closed => {
                Some(at.saturating_add(UNDO_WINDOW_MS))
            }
            _ => None,
        }
    }

    pub fn ring_until(&self) -> Option<u64> {
        match self.standing {
            Standing::Finished { due, .. } if !self.closed => Some(due.saturating_add(RING_UP_MS)),
            _ => None,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn pressed(&self, control: Control, seen: u32, now: u64) -> Result<Self, Changed> {
        let refused = Changed {
            revision: self.revision,
        };
        if seen != self.revision {
            return Err(refused);
        }
        let rang = matches!(self.standing, Standing::Finished { .. }) && !self.closed;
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
            (Control::Done, standing) if rang => {
                return Ok(self.moved_to(standing).close());
            }
            (Control::More, _) if rang => Standing::Running {
                ends_at: now.saturating_add(MORE_MS),
            },
            (Control::Restart, Standing::Finished { .. }) => Standing::Running {
                ends_at: now.saturating_add(self.length.ms()),
            },
            _ => return Err(refused),
        };
        Ok(self.moved_to(standing))
    }

    pub fn came_due(&self, now: u64) -> Option<(Self, Rung)> {
        let due = self.alarm().filter(|due| now >= *due)?;
        let finished = self.moved_to(Standing::Finished { due, rang_at: now });
        Some((finished, Rung { due, at: now }))
    }

    pub fn close(&self) -> Self {
        let closes = matches!(
            self.standing,
            Standing::Cancelled { .. } | Standing::Finished { .. }
        );
        Self {
            closed: self.closed || closes,
            ..*self
        }
    }

    pub fn chat_went_on(&self, said_at: u64) -> Self {
        match self.standing {
            Standing::Cancelled { at, .. } | Standing::Finished { rang_at: at, .. }
                if at <= said_at && !self.closed =>
            {
                self.moved_to(self.standing).close()
            }
            _ => *self,
        }
    }

    fn left_until(&self, ends_at: u64, now: u64) -> u64 {
        ends_at
            .saturating_sub(now)
            .min(self.length.ms().max(MORE_MS))
    }

    fn moved_to(&self, standing: Standing) -> Self {
        Self {
            length: self.length,
            revision: self.revision.saturating_add(1),
            standing,
            closed: false,
        }
    }
}

#[cfg(test)]
#[path = "timer_tests.rs"]
mod tests;
