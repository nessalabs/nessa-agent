use nessa_copies_core::artifact::{CopyFact, CopyStep, There, Trouble};

const TRUSTING: CopyStep = CopyStep::Save { trust_cloud: true };

#[test]
fn a_copy_is_sent_until_it_says_the_change() {
    let fact = CopyFact::default();
    assert_eq!(fact.next(Some(1)), TRUSTING);
    let sending = fact.before_saving();
    assert_eq!((sending.there, sending.says), (There::Maybe, None));
    let saved = sending.saved(1);
    assert_eq!(saved.next(Some(1)), CopyStep::Rest);
    assert_eq!(saved.next(Some(2)), TRUSTING);
}

#[test]
fn a_copy_that_may_be_there_is_removed_when_unwanted() {
    let sending = CopyFact::default().before_saving();
    assert_eq!(CopyFact::default().next(None), CopyStep::Rest);
    assert_eq!(sending.next(None), CopyStep::Remove);
    assert_eq!(sending.removed().next(None), CopyStep::Rest);
}

#[test]
fn after_a_removal_was_tried_the_copy_is_saved_anew() {
    let leaving = CopyFact::default().saved(1).before_removing();
    assert_eq!(leaving.next(Some(1)), CopyStep::Save { trust_cloud: false });
    assert_eq!(leaving.before_saving().there, There::Leaving);
    assert_eq!(leaving.saved(1).there, There::Maybe);
}

#[test]
fn trouble_waits_for_another_change_or_the_next_comparison() {
    let failed = CopyFact::default().troubled(Trouble::Failed { change: 1 });
    let full = CopyFact::default().troubled(Trouble::Full { change: 1 });
    assert_eq!(failed.next(Some(1)), CopyStep::Rest);
    assert_eq!(failed.next(Some(2)), TRUSTING);
    assert_eq!(full.next(Some(1)), CopyStep::Rest);
    assert_eq!(full.compared(false).next(Some(1)), TRUSTING);
    assert_eq!(failed.compared(false).next(Some(1)), TRUSTING);
}

#[test]
fn a_removal_that_failed_is_tried_again_and_says_so_until_it_is_done() {
    let failed = CopyFact::default()
        .saved(1)
        .before_removing()
        .troubled(Trouble::NotRemoved);
    assert_eq!(failed.next(None), CopyStep::Remove);
    assert_eq!(failed.before_removing(), failed);
    assert_eq!(failed.next(Some(1)), CopyStep::Save { trust_cloud: false });
    assert_eq!(failed.removed(), CopyFact::default());
}

#[test]
fn comparing_finds_missing_copies_and_ones_that_should_not_be_there() {
    let saved = CopyFact::default().saved(1);
    assert_eq!(saved.compared(true), saved);
    assert_eq!(saved.compared(false).next(Some(1)), TRUSTING);
    let stray = CopyFact::default().compared(true);
    assert_eq!(stray.next(None), CopyStep::Remove);
}
