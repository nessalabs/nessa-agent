use crate::run::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    pub now: Option<State>,
    pub same_command: bool,
    pub others_running: usize,
    pub chat_is_going: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartAnswer {
    Start,
    RunsAlready,
    AnotherCommandRuns,
    IsStopping,
    TooMany,
    ChatIsGoing,
}

pub fn may_start(asked: Asked, most: usize) -> StartAnswer {
    if asked.chat_is_going {
        return StartAnswer::ChatIsGoing;
    }
    match asked.now {
        Some(state) if state.stop_wanted() => StartAnswer::IsStopping,
        Some(state) if !state.is_over() && asked.same_command => StartAnswer::RunsAlready,
        Some(state) if !state.is_over() => StartAnswer::AnotherCommandRuns,
        _ if asked.others_running >= most => StartAnswer::TooMany,
        _ => StartAnswer::Start,
    }
}
