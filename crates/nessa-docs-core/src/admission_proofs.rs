use crate::admission::{
    adds_only_as, fits, is_outside, number_from, state_fits, state_growth, STATE_PER_CHANGE,
    STATE_PER_DOCUMENT,
};

#[kani::proof]
#[kani::unwind(4)]
fn proof_livedoc_003_a_change_adds_only_under_numbers_its_person_holds() {
    let person: u8 = kani::any();
    let holders: [Option<u8>; 3] = kani::any();
    let writers: [usize; 2] = kani::any();
    kani::assume(writers.iter().all(|writer| *writer < 3));
    let allowed = adds_only_as(&person, &writers, |writer| holders[writer]);
    kani::cover!(allowed);
    kani::cover!(!allowed && holders[writers[0]] == Some(person));
    kani::cover!(!allowed && holders[writers[1]].is_none());
    assert_eq!(
        allowed,
        holders[writers[0]] == Some(person) && holders[writers[1]] == Some(person)
    );
}

#[kani::proof]
fn proof_livedoc_003_a_document_never_passes_its_limit() {
    let document: usize = kani::any();
    let added: usize = kani::any();
    let limit: usize = kani::any();
    let answer = fits(document, added, limit);
    kani::cover!(answer);
    kani::cover!(document.checked_add(added).is_none());
    assert_eq!(answer, document as u128 + added as u128 <= limit as u128);
}

#[kani::proof]
fn proof_livedoc_010_a_history_never_passes_its_limit() {
    let state: usize = kani::any();
    let change: usize = kani::any();
    let document: usize = kani::any();
    let after = state.saturating_add(state_growth(change));
    let limit = document as u128 * STATE_PER_DOCUMENT as u128;
    kani::assume(limit < usize::MAX as u128);
    kani::cover!(state_fits(after, document));
    kani::cover!(!state_fits(after, document));
    if state_fits(after, document) {
        assert!(state as u128 + change as u128 * STATE_PER_CHANGE as u128 <= limit);
    }
}

#[kani::proof]
fn proof_livedoc_020_the_gateways_number_is_below_every_persons() {
    let gateway = number_from(kani::any(), false);
    let person = number_from(kani::any(), true);
    kani::cover!(gateway == 1);
    kani::cover!(person == u32::MAX / 2);
    assert!(0 < gateway && gateway < person && !is_outside(person));
}
