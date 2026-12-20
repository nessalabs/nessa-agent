use crate::{IdentityError, SlotId};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Incarnation(u64);

impl Incarnation {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u64) -> Result<Self, IdentityError> {
        if value == 0 {
            return Err(IdentityError::Zero {
                field: "incarnation",
            });
        }
        Ok(Self(value))
    }

    pub fn next(self) -> Result<Self, IdentityError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(IdentityError::Exhausted {
                field: "incarnation",
            })
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReplicaIdCore<S> {
    slot: S,
    incarnation: Incarnation,
}

pub type ReplicaId = ReplicaIdCore<SlotId>;

impl<S> ReplicaIdCore<S> {
    pub fn new(slot: S, incarnation: Incarnation) -> Self {
        Self { slot, incarnation }
    }

    pub fn restarted(&self) -> Result<Self, IdentityError>
    where
        S: Clone,
    {
        Ok(Self {
            slot: self.slot.clone(),
            incarnation: self.incarnation.next()?,
        })
    }

    pub fn slot(&self) -> &S {
        &self.slot
    }

    pub fn incarnation(&self) -> Incarnation {
        self.incarnation
    }
}
