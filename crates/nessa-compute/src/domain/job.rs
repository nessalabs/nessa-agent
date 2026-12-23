use super::{JobName, Machine};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Job {
    pub machine: Machine,
    pub name: JobName,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JobState {
    Running,
    Ended(i32),
    Stopped,
    Lost,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JobRead {
    pub state: JobState,
    pub output: Vec<u8>,
    pub output_bytes: u64,
}
