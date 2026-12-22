#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SetupStep {
    Row,
    Project,
    Live,
}

impl SetupStep {
    pub const ALL: [Self; 3] = [Self::Row, Self::Project, Self::Live];

    pub fn code(self) -> u8 {
        match self {
            Self::Row => 1,
            Self::Project => 2,
            Self::Live => 3,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Row),
            2 => Some(Self::Project),
            3 => Some(Self::Live),
            _ => None,
        }
    }

    pub fn is_live(self) -> bool {
        self == Self::Live
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupEffect {
    MakeProject,
    GoLive,
    Done,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupRefusal {
    Blocked,
    Ended,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SetupFacts {
    pub recorded: SetupStep,
    pub blocked: bool,
    pub ended: bool,
}

pub fn admitted(blocked: bool, ended: bool) -> Result<(), SetupRefusal> {
    if blocked {
        return Err(SetupRefusal::Blocked);
    }
    if ended {
        return Err(SetupRefusal::Ended);
    }
    Ok(())
}

pub fn next_effect(facts: SetupFacts) -> Result<SetupEffect, SetupRefusal> {
    admitted(facts.blocked, facts.ended)?;
    Ok(match facts.recorded {
        SetupStep::Row => SetupEffect::MakeProject,
        SetupStep::Project => SetupEffect::GoLive,
        SetupStep::Live => SetupEffect::Done,
    })
}

pub fn recorded_after(effect: SetupEffect) -> SetupStep {
    match effect {
        SetupEffect::MakeProject => SetupStep::Project,
        SetupEffect::GoLive | SetupEffect::Done => SetupStep::Live,
    }
}

pub fn may_load(recorded: SetupStep, ended: bool, disk_matches_approved: bool) -> bool {
    recorded.is_live() && !ended && disk_matches_approved
}
