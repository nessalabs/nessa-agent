/// A policy revision. A later revision of the same source is a greater number.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PolicyRevision(u64);

impl PolicyRevision {
    /// A revision of `value`.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The number stored in this revision.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Whether `self` is strictly after `earlier`.
    pub const fn is_later_than(self, earlier: Self) -> bool {
        self.0 > earlier.0
    }
}
