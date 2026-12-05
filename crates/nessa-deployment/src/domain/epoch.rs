use super::IdentityError;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Epoch(u64);

impl Epoch {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u64) -> Result<Self, IdentityError> {
        if value == 0 {
            return Err(IdentityError::Zero { field: "epoch" });
        }
        Ok(Self(value))
    }

    pub fn next(self) -> Result<Self, IdentityError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(IdentityError::Exhausted { field: "epoch" })
    }

    pub fn get(self) -> u64 {
        self.0
    }

    pub fn against(self, fence: u64) -> Fenced {
        if fence > self.0 {
            Fenced::Deposed
        } else {
            Fenced::Holds
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fenced {
    Holds,
    Deposed,
}

#[cfg(test)]
mod tests {
    use super::{Epoch, Fenced};

    #[test]
    fn an_epoch_holds_a_fence_at_or_below_it_and_is_deposed_above_it() {
        let epoch = Epoch::new(5).unwrap();
        assert_eq!(epoch.against(0), Fenced::Holds);
        assert_eq!(epoch.against(5), Fenced::Holds);
        assert_eq!(epoch.against(6), Fenced::Deposed);
        assert_eq!(epoch.against(u64::MAX), Fenced::Deposed);
    }
}
