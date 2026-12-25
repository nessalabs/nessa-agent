use crate::record::{
    Cursor, Expected, HeldRecord, RecordRefusal, Resume, Shelf, MAX_RECORDS, MAX_RECORD_BYTES,
    MAX_SHELF_BYTES,
};

fn any_held(shelf: Shelf) -> Option<HeldRecord> {
    if !kani::any::<bool>() {
        return None;
    }
    let held = HeldRecord {
        revision: kani::any(),
        bytes: kani::any(),
    };
    kani::assume(held.revision >= 1 && held.revision <= shelf.revision);
    kani::assume(held.bytes <= MAX_RECORD_BYTES);
    kani::assume(shelf.records >= 1 && shelf.bytes >= u64::from(held.bytes));
    Some(held)
}

fn any_shelf() -> Shelf {
    let shelf = Shelf {
        revision: kani::any(),
        deletions: kani::any(),
        records: kani::any(),
        bytes: kani::any(),
    };
    kani::assume(shelf.records <= MAX_RECORDS && shelf.bytes <= MAX_SHELF_BYTES);
    shelf
}

fn any_expected() -> Expected {
    match kani::any::<u8>() % 3 {
        0 => Expected::Anything,
        1 => Expected::Absent,
        _ => Expected::At(kani::any()),
    }
}

fn holds(expected: Expected, held: Option<HeldRecord>) -> bool {
    match expected {
        Expected::Anything => true,
        Expected::Absent => held.is_none(),
        Expected::At(revision) => held.map(|held| held.revision) == Some(revision),
    }
}

#[kani::proof]
fn proof_plugrec_001_a_write_takes_the_next_revision_or_changes_nothing() {
    let shelf = any_shelf();
    let held = any_held(shelf);
    let expected = any_expected();
    let bytes: u32 = kani::any();
    let written = shelf.write(held, expected, bytes);
    kani::cover!(written.is_ok() && held.is_some());
    kani::cover!(written.is_ok() && held.is_none());
    kani::cover!(matches!(written, Err(RecordRefusal::Conflict { .. })));
    kani::cover!(written == Err(RecordRefusal::TooLarge));
    kani::cover!(written == Err(RecordRefusal::Full));
    kani::cover!(written == Err(RecordRefusal::Exhausted));
    match written {
        Ok(next) => {
            assert!(holds(expected, held));
            assert!(next.revision == shelf.revision + 1);
            assert!(next.deletions == shelf.deletions);
            assert!(next.records == shelf.records + u32::from(held.is_none()));
            let before = held.map_or(0, |held| u64::from(held.bytes));
            assert!(next.bytes + before == shelf.bytes + u64::from(bytes));
            assert!(next.records <= MAX_RECORDS && next.bytes <= MAX_SHELF_BYTES);
        }
        Err(RecordRefusal::Conflict { held: said }) => {
            assert!(!holds(expected, held));
            assert!(said == held.map(|held| held.revision));
        }
        Err(_) => assert!(holds(expected, held)),
    }
}

#[kani::proof]
fn proof_plugrec_001_a_deletion_takes_one_record_and_no_revision() {
    let shelf = any_shelf();
    let held = any_held(shelf);
    let expected = any_expected();
    let deleted = shelf.delete(held, expected);
    kani::cover!(matches!(deleted, Ok(Some(_))));
    kani::cover!(deleted == Ok(None));
    kani::cover!(matches!(deleted, Err(RecordRefusal::Conflict { .. })));
    match deleted {
        Ok(Some(next)) => {
            let held = held.unwrap();
            assert!(next.revision == shelf.revision);
            assert!(next.deletions == shelf.deletions + 1);
            assert!(next.records + 1 == shelf.records);
            assert!(next.bytes + u64::from(held.bytes) == shelf.bytes);
        }
        Ok(None) => assert!(held.is_none() && holds(expected, held)),
        Err(RecordRefusal::Conflict { .. }) => assert!(!holds(expected, held)),
        Err(refusal) => assert!(refusal == RecordRefusal::Exhausted && shelf.deletions == u64::MAX),
    }
}

#[kani::proof]
fn proof_plugrec_002_a_cursor_continues_only_when_nothing_was_deleted() {
    let shelf = any_shelf();
    let cursor = Cursor {
        revision: kani::any(),
        deletions: kani::any(),
    };
    let resumed = shelf.resume(Some(cursor));
    kani::cover!(resumed == Resume::Restart);
    kani::cover!(matches!(resumed, Resume::After(_)));
    let sound = cursor.revision == 0
        || cursor.deletions == shelf.deletions && cursor.revision <= shelf.revision;
    assert!((resumed == Resume::After(cursor.revision)) == sound);
    assert!((resumed == Resume::Restart) == !sound);
    assert!(shelf.resume(None) == Resume::After(0));
    let reached: u64 = kani::any();
    kani::assume(reached <= shelf.revision);
    assert!(shelf.resume(Some(shelf.cursor_at(reached))) == Resume::After(reached));
}

#[kani::proof]
fn proof_plugrec_002_a_shelf_begun_again_ends_the_cursors_of_the_one_before() {
    let before = any_shelf();
    let deletions: u64 = kani::any();
    let reached: u64 = kani::any();
    kani::assume(reached >= 1 && reached <= before.revision);
    let cursor = before.cursor_at(reached);
    let again = Shelf {
        revision: kani::any(),
        ..Shelf::begun(deletions)
    };
    let resumed = again.resume(Some(cursor));
    kani::cover!(resumed == Resume::Restart);
    assert!(resumed == Resume::Restart || deletions == before.deletions);
}

#[kani::proof]
fn proof_plugrec_002_a_deletion_ends_every_cursor_given_before_it() {
    let shelf = any_shelf();
    let held = any_held(shelf);
    let reached: u64 = kani::any();
    kani::assume(reached >= 1 && reached <= shelf.revision);
    let cursor = shelf.cursor_at(reached);
    if let Ok(Some(after)) = shelf.delete(held, Expected::Anything) {
        kani::cover!(true);
        assert!(after.resume(Some(cursor)) == Resume::Restart);
    }
}
