use crate::places::{deep_enough, landing};

#[kani::proof]
fn proof_bookmarks_003_a_block_never_lands_inside_itself() {
    let (from, length, to): (usize, usize, usize) = kani::any();
    let total: usize = kani::any();
    kani::assume(length > 0 && from <= total && length <= total - from && to <= total);
    match landing(from, length, to) {
        Some(at) => {
            assert!(at <= total - length);
            assert!(to <= from || to >= from + length);
            assert!((at == from) == (to == from || to == from + length));
            kani::cover!(at < from);
            kani::cover!(at == from);
            kani::cover!(at > from);
        }
        None => {
            assert!(to > from && to < from + length);
            kani::cover!(true);
        }
    }
}

#[kani::proof]
fn proof_bookmarks_004_nothing_goes_deeper_than_the_limit() {
    let (above, tall, most): (usize, usize, usize) = kani::any();
    if deep_enough(above, tall, most) {
        assert!(above <= most && tall <= most - above);
        kani::cover!(above + tall == most);
    } else {
        assert!(above > most || tall > most - above);
        kani::cover!(above.checked_add(tall).is_none());
        kani::cover!(above.checked_add(tall).is_some());
    }
}
