pub const MAX_REMINDERS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub until_ms: Option<u64>,
    pub set_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Before {
    pub revision: u64,
    pub kept: usize,
    pub reminder: Option<Reminder>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Set { until_ms: Option<u64> },
    Clear,
    Answered { came_at: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Kept(Reminder),
    Gone,
    Same,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

pub fn decide(before: Before, ask: Ask) -> Result<Outcome, Full> {
    match (ask, before.reminder) {
        (Ask::Set { .. }, None) if before.kept >= MAX_REMINDERS => Err(Full),
        (Ask::Set { until_ms }, _) => Ok(Outcome::Kept(Reminder {
            until_ms,
            set_at: before.revision.saturating_add(1),
        })),
        (Ask::Clear, Some(_)) => Ok(Outcome::Gone),
        (Ask::Answered { came_at }, Some(there)) if there.set_at <= came_at => Ok(Outcome::Gone),
        (Ask::Clear | Ask::Answered { .. }, _) => Ok(Outcome::Same),
    }
}
