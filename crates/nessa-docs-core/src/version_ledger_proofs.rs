use crate::version_ledger::{OwedFull, OwedVersion, VersionBy, VersionLedger, MAX_OWED};

fn any_by() -> VersionBy {
    match kani::any() {
        0u8 => VersionBy::Typing,
        1 => VersionBy::Edit,
        _ => VersionBy::Replacement,
    }
}

fn any_ledger() -> (VersionLedger, u64) {
    let count: usize = kani::any();
    kani::assume(count <= MAX_OWED);
    let owed: [OwedVersion; MAX_OWED] = core::array::from_fn(|_| OwedVersion {
        seq: kani::any(),
        by: any_by(),
    });
    let head: u64 = kani::any();
    kani::assume(head < u64::MAX);
    let owed = owed.into_iter().take(count);
    let ledger = VersionLedger::opened(head, kani::any(), kani::any(), owed);
    kani::assume(ledger.is_some());
    let Some(ledger) = ledger else {
        unreachable!("assumed open")
    };
    kani::cover!(count == MAX_OWED);
    kani::cover!(count == 0 && ledger.has_unversioned(head));
    (ledger, head)
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_a_change_is_unversioned_until_a_version_is_owed() {
    let (ledger, head) = any_ledger();
    kani::cover!(ledger.is_settled(head));
    kani::cover!(ledger.has_unversioned(head));
    assert!(ledger.is_valid_at(head + 1));
    assert!(ledger.has_unversioned(head + 1) && !ledger.is_settled(head + 1));
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_the_text_owes_a_version_only_for_new_changes() {
    let (mut ledger, head) = any_ledger();
    let before = ledger;
    match ledger.for_the_text_at(head) {
        Ok(owes) => {
            kani::cover!(owes[0].is_some());
            kani::cover!(owes[0].is_none());
            ledger.owe(owes);
            assert!(owes[1].is_none());
            assert_eq!(owes[0].is_some(), before.has_unversioned(head));
            assert!(ledger.is_valid_at(head) && !ledger.has_unversioned(head));
            assert!(ledger.is_settled(head) || ledger.is_owed(head));
        }
        Err(OwedFull) => {
            kani::cover!(true);
            assert!(before.has_unversioned(head));
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_an_edit_owes_the_version_of_typing_first() {
    let (mut ledger, head) = any_ledger();
    let before = ledger;
    let by = any_by();
    match ledger.for_an_edit_after(head, by) {
        Ok(owes) => {
            ledger.owe(owes);
            assert!(ledger.is_valid_at(head + 1) && !ledger.has_unversioned(head + 1));
            assert!(ledger.is_owed(head + 1));
            match owes {
                [Some(typing), Some(edit)] => {
                    kani::cover!(true);
                    assert!(before.has_unversioned(head));
                    assert_eq!((typing.seq, typing.by), (head, VersionBy::Typing));
                    assert_eq!((edit.seq, edit.by), (head + 1, by));
                }
                [Some(edit), None] => {
                    kani::cover!(true);
                    assert!(!before.has_unversioned(head));
                    assert_eq!((edit.seq, edit.by), (head + 1, by));
                }
                _ => panic!("an edit owes its own version"),
            }
        }
        Err(OwedFull) => kani::cover!(true),
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_a_version_from_elsewhere_settles() {
    let (mut ledger, head) = any_ledger();
    kani::assume(ledger.is_settled(head));
    let after = head + u64::from(kani::any::<bool>());
    kani::cover!(after > head);
    ledger.took_version(after);
    assert!(ledger.is_valid_at(after) && ledger.is_settled(after));
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_versions_are_made_oldest_first() {
    let (mut ledger, head) = any_ledger();
    let before = ledger;
    let seq: u64 = kani::any();
    let made = ledger.made(seq);
    kani::cover!(made);
    kani::cover!(!made && before.next_owed().is_some());
    let was_next = before.next_owed().is_some_and(|owed| owed.seq == seq);
    assert_eq!(made, was_next);
    assert!(ledger.is_valid_at(head));
    if made {
        assert_eq!(ledger.in_a_version(), seq);
        assert!(!ledger.is_owed(seq));
    } else {
        assert_eq!(ledger, before);
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_livedoc_003_no_version_left_makes_the_typing_unversioned_again() {
    let (mut ledger, head) = any_ledger();
    let before = ledger;
    ledger.capped();
    kani::cover!(before.next_owed().is_some() && ledger.has_unversioned(head));
    assert!(ledger.is_valid_at(head) && ledger.next_owed().is_none());
    assert_eq!(ledger.in_a_version(), before.in_a_version());
    assert_eq!(ledger.is_settled(head), ledger.in_a_version() == head);
    assert!(before.next_owed().is_none() || !ledger.is_settled(head));
}
