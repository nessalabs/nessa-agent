#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    PersonAsked,
    NeverGood,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase<Id> {
    Asking,
    SettingUp(Id),
    Ready(Id),
    Refused(Id),
    Removing { machine: Option<Id>, why: Why },
    Failed,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<Id> {
    Good(Id),
    NotYet,
    Unclear,
    RefusedForGood,
    Several,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found<Id> {
    Machine(Id),
    Nothing,
    RefusedForGood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    Nothing,
    Deleted,
    NotYet,
    LostItsLabel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<Id> {
    Answered(Answer<Id>),
    Woke(Found<Id>),
    PersonRemoves,
    RemovalAnswered(Gone),
    TriedAgain,
    TakenOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotNow,
    NoTriesLeft,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Life<Id> {
    attempt: u32,
    phase: Phase<Id>,
}

impl<Id: Clone + PartialEq> Life<Id> {
    pub const fn begun() -> Self {
        Self {
            attempt: 1,
            phase: Phase::Asking,
        }
    }

    pub fn restored(attempt: u32, phase: Phase<Id>) -> Option<Self> {
        (attempt > 0).then_some(Self { attempt, phase })
    }

    pub const fn attempt(&self) -> u32 {
        self.attempt
    }

    pub const fn phase(&self) -> &Phase<Id> {
        &self.phase
    }

    pub const fn machine(&self) -> Option<&Id> {
        match &self.phase {
            Phase::SettingUp(machine) | Phase::Ready(machine) | Phase::Refused(machine) => {
                Some(machine)
            }
            Phase::Removing { machine, .. } => machine.as_ref(),
            Phase::Asking | Phase::Failed | Phase::Removed => None,
        }
    }

    pub fn after(&self, event: Event<Id>) -> Result<Self, Refusal> {
        let phase = match event {
            Event::Answered(answer) => self.answered(answer)?,
            Event::Woke(found) => self.woke(found)?,
            Event::PersonRemoves => self.removes()?,
            Event::RemovalAnswered(gone) => self.removal(gone)?,
            Event::TriedAgain => return self.tried_again(),
            Event::TakenOff if self.phase == Phase::Removed => return Err(Refusal::NotNow),
            Event::TakenOff => Phase::Removed,
        };
        Ok(Self {
            attempt: self.attempt,
            phase,
        })
    }

    fn answered(&self, answer: Answer<Id>) -> Result<Phase<Id>, Refusal> {
        if !matches!(self.phase, Phase::Asking) {
            return Err(Refusal::NotNow);
        }
        Ok(match answer {
            Answer::Good(machine) => Phase::SettingUp(machine),
            Answer::NotYet | Answer::Unclear => Phase::Asking,
            Answer::RefusedForGood | Answer::Several => Phase::Removing {
                machine: None,
                why: Why::NeverGood,
            },
        })
    }

    fn woke(&self, found: Found<Id>) -> Result<Phase<Id>, Refusal> {
        let (Phase::SettingUp(own) | Phase::Ready(own) | Phase::Refused(own)) = &self.phase else {
            return Err(Refusal::NotNow);
        };
        Ok(match found {
            Found::Machine(id) if id == *own => Phase::Ready(id),
            Found::Machine(_) | Found::Nothing | Found::RefusedForGood => {
                Phase::Refused(own.clone())
            }
        })
    }

    fn removes(&self) -> Result<Phase<Id>, Refusal> {
        match &self.phase {
            Phase::Removing { .. } | Phase::Removed => Err(Refusal::NotNow),
            Phase::Asking
            | Phase::SettingUp(_)
            | Phase::Ready(_)
            | Phase::Refused(_)
            | Phase::Failed => Ok(Phase::Removing {
                machine: self.machine().cloned(),
                why: Why::PersonAsked,
            }),
        }
    }

    fn removal(&self, gone: Gone) -> Result<Phase<Id>, Refusal> {
        let Phase::Removing { why, .. } = &self.phase else {
            return Err(Refusal::NotNow);
        };
        Ok(match (gone, why) {
            (Gone::Nothing, Why::PersonAsked) => Phase::Removed,
            (Gone::Nothing, Why::NeverGood) => Phase::Failed,
            (Gone::Deleted | Gone::NotYet | Gone::LostItsLabel, _) => self.phase.clone(),
        })
    }

    fn tried_again(&self) -> Result<Self, Refusal> {
        if !matches!(self.phase, Phase::Failed) {
            return Err(Refusal::NotNow);
        }
        Ok(Self {
            attempt: self.attempt.checked_add(1).ok_or(Refusal::NoTriesLeft)?,
            phase: Phase::Asking,
        })
    }
}
