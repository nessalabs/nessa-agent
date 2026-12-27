use super::Failure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangePublication {
    Unchanged(Failure),
    Committed,
    Uncertain(Failure),
}
