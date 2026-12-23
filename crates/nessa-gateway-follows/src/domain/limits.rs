use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub follows: usize,
    pub reads_at_once: usize,
    pub read: Duration,
    pub write: Duration,
    pub ask_again: Duration,
}

impl Limits {
    pub const MOST_FOLLOW_ID_BYTES: usize = 64;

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
