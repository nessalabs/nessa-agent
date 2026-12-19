pub const MAX_REVISION: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Revision(u64);

impl Revision {
    pub const FIRST: Self = Self(1);

    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 || value > MAX_REVISION {
            None
        } else {
            Some(Self(value))
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn next(self) -> Option<Self> {
        if self.0 < MAX_REVISION {
            Some(Self(self.0 + 1))
        } else {
            None
        }
    }
}

#[cfg(kani)]
impl kani::Arbitrary for Revision {
    fn any() -> Self {
        let value: u64 = kani::any();
        kani::assume(value >= 1 && value <= MAX_REVISION);
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Milliseconds(u64);

impl Milliseconds {
    pub const fn new(value: u64) -> Option<Self> {
        if value > MAX_REVISION {
            None
        } else {
            Some(Self(value))
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[cfg(kani)]
impl kani::Arbitrary for Milliseconds {
    fn any() -> Self {
        let value: u64 = kani::any();
        kani::assume(value <= MAX_REVISION);
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_bounds_and_monotonic_next() {
        assert_eq!(Revision::new(0), None);
        assert_eq!(Revision::new(MAX_REVISION + 1), None);
        assert_eq!(Revision::new(1), Some(Revision::FIRST));
        assert_eq!(Revision::FIRST.next().map(Revision::get), Some(2));
        assert_eq!(Revision::new(MAX_REVISION).unwrap().next(), None);
    }

    #[test]
    fn milliseconds_bounds() {
        assert_eq!(Milliseconds::new(0).map(Milliseconds::get), Some(0));
        assert_eq!(
            Milliseconds::new(MAX_REVISION).map(Milliseconds::get),
            Some(MAX_REVISION)
        );
        assert_eq!(Milliseconds::new(MAX_REVISION + 1), None);
    }
}
