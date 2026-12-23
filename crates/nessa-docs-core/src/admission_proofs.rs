use crate::admission::fits;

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
