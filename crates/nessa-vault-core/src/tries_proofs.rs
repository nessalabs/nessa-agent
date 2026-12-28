use crate::tries::Waits;

fn any_waits() -> Waits {
    let waits = Waits {
        free: kani::any(),
        first_wait: kani::any(),
        longest_wait: kani::any(),
    };
    kani::assume(waits.first_wait > 0 && waits.first_wait <= waits.longest_wait);
    waits
}

#[kani::proof]
fn proof_vaultshort_007_waits_never_shrink_and_never_pass_the_longest() {
    let waits = any_waits();
    let wrong: u32 = kani::any();
    kani::assume(wrong < u32::MAX);
    let now = waits.seconds(wrong);
    let next = waits.seconds(wrong + 1);
    kani::cover!(now == 0 && next == waits.first_wait);
    kani::cover!(now > 0 && next == waits.longest_wait && now < next);
    kani::cover!(now == waits.longest_wait);
    assert!(now <= next);
    assert!(next <= waits.longest_wait);
    assert_eq!(now == 0, wrong < waits.free);
    if now > 0 && now < waits.longest_wait {
        assert!(next == waits.longest_wait || next == 2 * now);
    }
}

#[kani::proof]
fn proof_vaultshort_007_a_missing_count_costs_the_longest_wait() {
    let waits = any_waits();
    kani::assume(waits.free <= u32::MAX - u32::BITS);
    kani::cover!(waits.first_wait < waits.longest_wait);
    assert_eq!(waits.seconds(waits.worst()), waits.longest_wait);
}
