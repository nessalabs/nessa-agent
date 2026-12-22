/// What wrong passwords cost: none until `free` are wrong, then `first_wait`
/// seconds, doubling with each later one up to `longest_wait`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waits {
    pub free: u32,
    pub first_wait: u32,
    pub longest_wait: u32,
}

impl Waits {
    pub fn seconds(self, wrong: u32) -> u32 {
        let Some(doubled) = wrong.checked_sub(self.free) else {
            return 0;
        };
        self.first_wait
            .checked_shl(doubled)
            .filter(|wait| wait >> doubled == self.first_wait)
            .unwrap_or(self.longest_wait)
            .min(self.longest_wait)
    }

    /// A count that costs the longest wait, for a saved count that is gone.
    pub fn worst(self) -> u32 {
        self.free.saturating_add(u32::BITS)
    }
}
