use crate::admission::{adds_only_as, fits};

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
