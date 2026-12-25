#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Failed,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Open,
    Stopping,
    Ended(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life {
    standing: Standing,
    tries: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeRefusal {
    AlreadyEnded(End),
    StillGoing,
    DidNotFail(End),
    TooManyTries,
}

impl Life {
    pub const fn begun() -> Self {
        Self {
            standing: Standing::Open,
            tries: 1,
        }
    }

    pub const fn kept(standing: Standing, tries: u32) -> Option<Self> {
        if tries == 0 {
            return None;
        }
        Some(Self { standing, tries })
    }

    pub const fn standing(self) -> Standing {
        self.standing
    }

    pub const fn tries(self) -> u32 {
        self.tries
    }

    pub const fn is_looked_after(self) -> bool {
        !matches!(self.standing, Standing::Ended(_))
    }

    pub const fn stop(self) -> Result<Self, LifeRefusal> {
        match self.standing {
            Standing::Ended(end) => Err(LifeRefusal::AlreadyEnded(end)),
            Standing::Open | Standing::Stopping => Ok(Self {
                standing: Standing::Stopping,
                ..self
            }),
        }
    }

    pub const fn end(self, end: End) -> Result<Self, LifeRefusal> {
        match self.standing {
            Standing::Ended(before) => Err(LifeRefusal::AlreadyEnded(before)),
            Standing::Open | Standing::Stopping => Ok(Self {
                standing: Standing::Ended(end),
                ..self
            }),
        }
    }

    pub const fn try_again(self) -> Result<Self, LifeRefusal> {
        match self.standing {
            Standing::Open | Standing::Stopping => Err(LifeRefusal::StillGoing),
            Standing::Ended(End::Failed) => match self.tries.checked_add(1) {
                Some(tries) => Ok(Self {
                    standing: Standing::Open,
                    tries,
                }),
                None => Err(LifeRefusal::TooManyTries),
            },
            Standing::Ended(end) => Err(LifeRefusal::DidNotFail(end)),
        }
    }
}
