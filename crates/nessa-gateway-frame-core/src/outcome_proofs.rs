use crate::{happened, Does, Failed, Happened, Said};

fn does() -> Does {
    if kani::any() {
        Does::Reads
    } else {
        Does::Changes
    }
}

fn failed() -> Failed {
    match kani::any::<u8>() {
        0 => Failed::BeforeTheHandler,
        1 => Failed::Refused(Said::NothingHappened),
        2 => Failed::Refused(Said::CannotTell),
        3 => Failed::AnswerDoesNotFit,
        4 => Failed::Broke,
        5 => Failed::DeadlinePassed,
        _ => Failed::CallerLeft,
    }
}

#[kani::proof]
fn proof_gwcall_002_no_is_said_only_when_nothing_can_have_happened() {
    let (does, failed) = (does(), failed());
    let known = does == Does::Reads
        || failed == Failed::BeforeTheHandler
        || failed == Failed::Refused(Said::NothingHappened);
    let told = happened(does, failed);
    kani::cover!(told == Happened::No && does == Does::Changes);
    kani::cover!(told == Happened::No && does == Does::Reads);
    kani::cover!(told == Happened::Unknown);
    assert!((told == Happened::No) == known);
}
