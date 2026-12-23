use std::time::Duration;

/// How much one connection may follow, and how long each step may take.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub follows: usize,
    pub reads_at_once: usize,
    pub read: Duration,
    pub write: Duration,
    /// A follow asks this often whether its caller may still read, and tells
    /// this late a place that moved without a change to tell.
    pub ask_again: Duration,
}

impl Limits {
    pub const MOST_FOLLOW_ID_BYTES: usize = 64;

    /// The limits of one connection. The times are its own.
    pub const fn new(read: Duration, write: Duration) -> Self {
        Self {
            follows: 64,
            reads_at_once: 4,
            read,
            write,
            ask_again: Duration::from_secs(60),
        }
    }
}
