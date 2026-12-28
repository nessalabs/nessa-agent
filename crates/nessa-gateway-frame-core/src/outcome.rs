#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Reads,
    Changes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    NothingHappened,
    CannotTell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    BeforeTheHandler,
    Refused(Said),
    AnswerDoesNotFit,
    Broke,
    DeadlinePassed,
    CallerLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happened {
    No,
    Unknown,
}

pub const fn happened(does: Does, failed: Failed) -> Happened {
    match (does, failed) {
        (Does::Reads, _)
        | (Does::Changes, Failed::BeforeTheHandler | Failed::Refused(Said::NothingHappened)) => {
            Happened::No
        }
        (
            Does::Changes,
            Failed::Refused(Said::CannotTell)
            | Failed::AnswerDoesNotFit
            | Failed::Broke
            | Failed::DeadlinePassed
            | Failed::CallerLeft,
        ) => Happened::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILED: [Failed; 7] = [
        Failed::BeforeTheHandler,
        Failed::Refused(Said::NothingHappened),
        Failed::Refused(Said::CannotTell),
        Failed::AnswerDoesNotFit,
        Failed::Broke,
        Failed::DeadlinePassed,
        Failed::CallerLeft,
    ];

    #[test]
    fn a_change_says_nothing_happened_only_when_that_is_known() {
        use Happened::{No, Unknown};
        assert_eq!(
            FAILED.map(|failed| happened(Does::Changes, failed)),
            [No, No, Unknown, Unknown, Unknown, Unknown, Unknown]
        );
    }

    #[test]
    fn a_read_never_leaves_its_caller_wondering() {
        assert_eq!(
            FAILED.map(|failed| happened(Does::Reads, failed)),
            [Happened::No; 7]
        );
    }
}
