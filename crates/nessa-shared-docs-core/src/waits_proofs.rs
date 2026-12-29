use crate::waits::{join_wait_ms, replace_wait_ms, FIRST_WAIT_MS, LONGEST_WAIT_MS};

#[kani::proof]
fn proof_shareddoc_008_waits_stay_between_a_second_and_forty_five() {
    let wait = join_wait_ms(kani::any(), kani::any());
    kani::cover!(wait == FIRST_WAIT_MS);
    kani::cover!(wait > LONGEST_WAIT_MS);
    assert!(wait >= FIRST_WAIT_MS && wait <= LONGEST_WAIT_MS + LONGEST_WAIT_MS / 2);
}

#[kani::proof]
fn proof_shareddoc_007_replacing_again_waits_longer() {
    let tries: usize = kani::any();
    kani::assume(tries < usize::MAX);
    kani::cover!(replace_wait_ms(tries) < replace_wait_ms(tries + 1));
    kani::cover!(tries > 0 && replace_wait_ms(tries) == replace_wait_ms(tries + 1));
    assert!(replace_wait_ms(tries) <= replace_wait_ms(tries + 1));
    assert!(tries == 0 || replace_wait_ms(tries) >= 30_000);
}
