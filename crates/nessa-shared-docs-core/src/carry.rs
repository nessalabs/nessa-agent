#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Away,
    Loading { through: u64, head: u64 },
    Reading { head: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ours {
    Nothing,
    Kept,
    Sent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    pub generation: u64,
    pub order: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Welcome {
    pub generation: u64,
    pub start_over: bool,
    pub saved: Option<u64>,
    pub after: u64,
    pub head: u64,
}

impl Welcome {
    pub fn adds_up(&self, held: u64) -> bool {
        let starts_at = match self.saved {
            Some(through) => through,
            None if held == 0 && self.generation > 1 => self.after,
            None => held,
        };
        self.generation > 0 && self.after == starts_at && self.after <= self.head
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Joined {
    pub start_over: bool,
    pub load: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Next {
    Deal,
    Known,
    Gap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contradiction;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Carry {
    generation: u64,
    held: u64,
    phase: Phase,
    ours: Ours,
    unfit: bool,
}

impl Default for Carry {
    fn default() -> Self {
        Self::new()
    }
}

impl Carry {
    pub const fn new() -> Self {
        Self {
            generation: 0,
            held: 0,
            phase: Phase::Away,
            ours: Ours::Nothing,
            unfit: false,
        }
    }

    pub fn is_valid(&self) -> bool {
        let phase = match self.phase {
            Phase::Away => self.ours != Ours::Sent,
            Phase::Loading { through, head } => {
                self.generation > 0 && through <= head && self.ours != Ours::Sent
            }
            Phase::Reading { head } => self.generation > 0 && self.held <= head,
        };
        phase
            && (self.generation > 0
                || (self.held == 0 && self.ours == Ours::Nothing && !self.unfit))
    }

    pub fn place(&self) -> Option<Place> {
        (self.generation > 0).then_some(Place {
            generation: self.generation,
            order: self.held,
        })
    }

    pub fn joined(&mut self, welcome: Welcome) -> Result<Joined, Contradiction> {
        let Welcome {
            generation,
            saved,
            after,
            head,
            ..
        } = welcome;
        let is_new = welcome.start_over || self.generation != generation;
        let held = if is_new { 0 } else { self.held };
        if self.phase != Phase::Away || !welcome.adds_up(held) {
            return Err(Contradiction);
        }
        if is_new {
            *self = Self::new();
            self.generation = generation;
        }
        self.phase = match saved {
            Some(through) => Phase::Loading { through, head },
            None => {
                self.held = after;
                Phase::Reading { head }
            }
        };
        Ok(Joined {
            start_over: is_new,
            load: saved.is_some(),
        })
    }

    pub fn loaded(&mut self, fits: bool) -> bool {
        let Phase::Loading { through, head } = self.phase else {
            return false;
        };
        self.held = through;
        self.unfit = !fits;
        self.phase = Phase::Reading { head };
        true
    }

    pub fn next(&self, order: u64) -> Next {
        match self.phase {
            Phase::Reading { .. } if order <= self.held => Next::Known,
            Phase::Reading { .. } if order == self.held + 1 => Next::Deal,
            _ => Next::Gap,
        }
    }

    pub fn dealt(&mut self, fits: bool) -> bool {
        let Phase::Reading { head } = self.phase else {
            return false;
        };
        let Some(held) = self.held.checked_add(1) else {
            return false;
        };
        self.held = held;
        self.unfit |= !fits;
        self.phase = Phase::Reading {
            head: head.max(held),
        };
        true
    }

    pub fn diverged(&mut self) {
        self.unfit |= self.generation > 0;
    }

    pub fn is_at_the_end(&self) -> bool {
        matches!(self.phase, Phase::Reading { head } if head == self.held)
    }

    pub fn may_make(&self) -> bool {
        self.is_at_the_end() && !self.unfit && self.ours == Ours::Nothing
    }

    pub fn must_send(&self) -> bool {
        self.is_at_the_end() && self.ours == Ours::Kept
    }

    pub fn made(&mut self) -> bool {
        let may = self.may_make();
        if may {
            self.ours = Ours::Kept;
        }
        may
    }

    pub fn sent(&mut self) -> bool {
        let must = self.must_send();
        if must {
            self.ours = Ours::Sent;
        }
        must
    }

    pub fn not_placed(&mut self) {
        if self.ours == Ours::Sent {
            self.ours = Ours::Kept;
        }
    }

    pub fn answered(&mut self) {
        self.ours = Ours::Nothing;
    }

    pub fn waits_for_answer(&self) -> bool {
        self.ours != Ours::Nothing
    }

    pub fn may_save(&self) -> Option<u64> {
        let reading = matches!(self.phase, Phase::Reading { .. });
        (reading && !self.unfit && self.held > 0).then_some(self.held)
    }

    pub fn must_replace(&self) -> Option<u64> {
        (self.is_at_the_end() && self.unfit).then_some(self.held)
    }

    pub fn lost(&mut self) {
        self.phase = Phase::Away;
        self.not_placed();
    }

    pub fn forget(&mut self) {
        *self = Self::new();
    }
}

#[cfg(kani)]
impl Carry {
    pub(crate) fn any_for_proofs() -> Self {
        let phase = match kani::any::<u8>() % 3 {
            0 => Phase::Away,
            1 => Phase::Loading {
                through: kani::any(),
                head: kani::any(),
            },
            _ => Phase::Reading { head: kani::any() },
        };
        let ours = match kani::any::<u8>() % 3 {
            0 => Ours::Nothing,
            1 => Ours::Kept,
            _ => Ours::Sent,
        };
        Self {
            generation: kani::any(),
            held: kani::any(),
            phase,
            ours,
            unfit: kani::any(),
        }
    }
}
