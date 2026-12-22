use crate::saved_log::{EndReason, OwedVersion, SavedLog, StepRefusal, VersionBy, MAX_OWED};

fn any_by() -> VersionBy {
    match kani::any() {
        0u8 => VersionBy::Typing,
        1 => VersionBy::Edit,
        _ => VersionBy::Replacement,
    }
}

fn any_log() -> SavedLog {
    let count: usize = kani::any();
    kani::assume(count <= MAX_OWED);
    let owed: [OwedVersion; MAX_OWED] = core::array::from_fn(|_| OwedVersion {
        seq: kani::any(),
        by: any_by(),
    });
    let log = SavedLog::opened(
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
        owed.into_iter().take(count),
    );
    kani::assume(log.is_some());
    let Some(log) = log else {
        unreachable!("assumed open")
    };
    kani::cover!(count == MAX_OWED);
    kani::cover!(count == 0 && log.has_unversioned());
    log
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_a_change_keeps_the_log_valid() {
    let mut log = any_log();
    let before = log;
    match log.change() {
        Ok(write) => {
            kani::cover!(true);
            assert!(write.adds && write.owes == [None, None]);
            assert_eq!(write.head, before.head() + 1);
            assert_eq!(log.change(), Err(StepRefusal::Interrupted));
            assert_eq!(log.version(), Err(StepRefusal::Interrupted));
            assert_eq!(log.edit(any_by()), Err(StepRefusal::Interrupted));
            assert_eq!(log.copy(), None);
            assert_eq!(log.saved(), Some(write));
            assert!(log.is_valid() && log.has_unversioned());
            assert_eq!(log.head(), before.head() + 1);
        }
        Err(refusal) => {
            kani::cover!(true);
            assert_eq!(refusal, StepRefusal::LogFull);
            assert_eq!(log, before);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_a_version_is_owed_at_the_head_and_only_for_new_changes() {
    let mut log = any_log();
    let before = log;
    match log.version() {
        Ok(Some(write)) => {
            kani::cover!(true);
            assert!(before.has_unversioned() && !write.adds);
            log.saved();
            assert!(log.is_valid() && !log.has_unversioned());
            assert!(log.is_owed(before.head()));
            assert_eq!(log.head(), before.head());
        }
        Ok(None) => {
            kani::cover!(true);
            assert!(!before.has_unversioned() && log == before);
        }
        Err(refusal) => {
            kani::cover!(true);
            assert_eq!(refusal, StepRefusal::OwedFull);
            assert_eq!(log, before);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_another_version_is_taken_only_when_settled() {
    let mut log = any_log();
    let before = log;
    let adds: bool = kani::any();
    match log.take_version(adds) {
        Ok(Some(write)) => {
            kani::cover!(adds);
            kani::cover!(!adds);
            assert!(before.is_settled() && write.adds == adds);
            log.saved();
            assert!(log.is_valid() && log.is_settled());
            assert_eq!(log.head(), before.head() + u64::from(adds));
        }
        Ok(None) => {
            kani::cover!(true);
            assert!(!before.is_settled() && log == before);
        }
        Err(refusal) => {
            assert_eq!(refusal, StepRefusal::LogFull);
            assert_eq!(log, before);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_an_unchanged_save_owes_only_typing() {
    let mut log = any_log();
    let before = log;
    match log.unchanged() {
        Ok(write) => {
            log.saved();
            assert!(!write.adds && !write.settles && write.owes[1].is_none());
            assert!(log.is_valid() && !log.has_unversioned());
            assert_eq!(log.head(), before.head());
            assert_eq!(write.owes[0].is_some(), before.has_unversioned());
            assert!(log.is_settled() || log.is_owed(log.head()));
        }
        Err(_) => assert_eq!(log, before),
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_an_edit_owes_the_version_of_typing_first() {
    let mut log = any_log();
    let before = log;
    let by = any_by();
    match log.edit(by) {
        Ok(write) => {
            assert!(write.adds);
            log.saved();
            assert!(log.is_valid() && !log.has_unversioned());
            assert!(log.is_owed(before.head() + 1));
            match write.owes {
                [Some(typing), Some(edit)] => {
                    kani::cover!(true);
                    assert!(before.has_unversioned());
                    assert_eq!((typing.seq, typing.by), (before.head(), VersionBy::Typing));
                    assert_eq!((edit.seq, edit.by), (log.head(), by));
                }
                [Some(edit), None] => {
                    kani::cover!(true);
                    assert!(!before.has_unversioned());
                    assert_eq!((edit.seq, edit.by), (log.head(), by));
                }
                _ => panic!("an edit owes its own version"),
            }
        }
        Err(refusal) => {
            kani::cover!(refusal == StepRefusal::OwedFull);
            kani::cover!(refusal == StepRefusal::LogFull);
            assert_eq!(log, before);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_versions_are_made_oldest_first_and_copies_wait_for_them() {
    let mut log = any_log();
    let before = log;
    let seq: u64 = kani::any();
    let made = log.made(seq);
    kani::cover!(made);
    kani::cover!(!made && before.next_owed().is_some());
    assert_eq!(made, before.next_owed().is_some_and(|owed| owed.seq == seq));
    assert!(log.is_valid());
    if made {
        assert_eq!(log.in_a_version(), seq);
        assert!(!log.is_owed(seq));
    }
    let copied = log.copy();
    kani::cover!(copied.is_some());
    kani::cover!(copied.is_none() && log.next_owed().is_some());
    assert!(log.is_valid());
    if let Some(through) = copied {
        kani::cover!(log.has_unversioned());
        assert!(log.next_owed().is_none());
        assert_eq!((through, log.copied()), (log.head(), log.head()));
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_no_version_left_makes_the_typing_unversioned_again() {
    let mut log = any_log();
    let before = log;
    log.capped();
    kani::cover!(before.next_owed().is_some() && log.has_unversioned());
    assert!(log.is_valid() && log.next_owed().is_none());
    assert_eq!(log.in_a_version(), before.in_a_version());
    assert_eq!(log.is_settled(), log.in_a_version() == log.head());
    assert!(before.next_owed().is_none() || !log.is_settled());
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_an_ended_session_decides_nothing_more() {
    let mut log = any_log();
    if kani::any() {
        let _ = log.change();
        kani::cover!(true);
    }
    assert_eq!(log.end(EndReason::Reload), EndReason::Reload);
    assert_eq!(log.end(EndReason::Removed), EndReason::Reload);
    let ended = log;
    let refused = StepRefusal::Ended(EndReason::Reload);
    assert_eq!(log.change(), Err(refused));
    assert_eq!(log.version(), Err(refused));
    assert_eq!(log.edit(any_by()), Err(refused));
    assert_eq!(log.saved(), None);
    assert_eq!(log.copy(), None);
    assert_eq!(log, ended);
}
