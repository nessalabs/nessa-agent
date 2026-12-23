use crate::admission::{fits, number_from};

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
fn proof_livedoc_020_the_gateways_number_is_below_every_persons() {
    let gateway = number_from(kani::any(), false);
    let person = number_from(kani::any(), true);
    kani::cover!(gateway == 1);
    kani::cover!(person == u32::MAX / 2);
    assert!(0 < gateway && gateway < person && person <= u32::MAX / 2);
}
