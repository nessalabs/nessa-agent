#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Revision(u64);

impl Revision {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
    Committed(Revision),
    Conflict,
    Deposed,
}

#[cfg(test)]
mod tests {
    use super::{Applied, Revision};

    #[test]
    fn revision_preserves_value_and_order() {
        let low = Revision::new(0);
        let high = Revision::new(u64::MAX);
        assert_eq!(low.get(), 0);
        assert_eq!(high.get(), u64::MAX);
        assert!(low < high);
        assert_eq!(
            Applied::Committed(low),
            Applied::Committed(Revision::new(0))
        );
        assert_ne!(Applied::Conflict, Applied::Deposed);
    }
}
