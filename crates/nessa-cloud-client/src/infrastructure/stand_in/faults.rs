use crate::application::Arrival;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    None,
    NeverLeaves,
    LosesTheRequest,
    LosesTheAnswer,
    ArrivesLate,
    Hangs,
    AnswerTooLarge,
    Says(Arrival),
    SaysAfterDoing(Arrival),
}
