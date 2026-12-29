#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreProblem {
    Locked,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub account: String,
    pub device: String,
}

pub trait Sessions: Send + Sync {
    fn current(&self) -> Option<Session>;
}
