#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SetupStep {
    Row,
    Project,
    Own,
    Live,
}

impl SetupStep {
    pub const ALL: [Self; 4] = [Self::Row, Self::Project, Self::Own, Self::Live];

    pub fn code(self) -> u8 {
        match self {
            Self::Row => 1,
            Self::Project => 2,
            Self::Own => 3,
            Self::Live => 4,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Row),
            2 => Some(Self::Project),
            3 => Some(Self::Own),
            4 => Some(Self::Live),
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
    MakeOwnConversation,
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

pub fn next_effect(facts: SetupFacts) -> Result<SetupEffect, SetupRefusal> {
    if facts.ended {
        return Err(SetupRefusal::Ended);
    }
    if facts.blocked {
        return Err(SetupRefusal::Blocked);
    }
    Ok(match facts.recorded {
        SetupStep::Row => SetupEffect::MakeProject,
        SetupStep::Project => SetupEffect::MakeOwnConversation,
        SetupStep::Own => SetupEffect::GoLive,
        SetupStep::Live => SetupEffect::Done,
    })
}

pub fn recorded_after(effect: SetupEffect) -> SetupStep {
    match effect {
        SetupEffect::MakeProject => SetupStep::Project,
        SetupEffect::MakeOwnConversation => SetupStep::Own,
        SetupEffect::GoLive | SetupEffect::Done => SetupStep::Live,
    }
}

pub fn may_load(recorded: SetupStep, ended: bool, disk_matches_approved: bool) -> bool {
    recorded.is_live() && !ended && disk_matches_approved
}
