use std::time::Duration;

/// How much one connection may follow, and how long each step may take.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub follows: usize,
    pub reads_at_once: usize,
    pub read: Duration,
    pub write: Duration,
    /// A quiet follow asks this often whether its caller may still read.
    pub ask_again: Duration,
}

impl Limits {
    pub const MOST_FOLLOW_ID_BYTES: usize = 64;
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            follows: 64,
            reads_at_once: 4,
            read: Duration::from_secs(10),
            write: Duration::from_secs(5),
            ask_again: Duration::from_secs(60),
        }
    }
}
