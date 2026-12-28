use crate::{may_answer, LettingIn};

#[kani::proof]
fn proof_acctkey_002_the_first_promise_and_what_fits_it_stay() {
    let promise: u8 = kani::any();
    let (first, second): (u8, u8) = (kani::any(), kani::any());
    let fits = |promise: &u8, shown: &u8| promise == shown;
    let one = LettingIn::keeps(promise).reads(first, fits);
    kani::cover!(one.shown().is_some());
    kani::cover!(one.shown().is_none());
    assert_eq!(one.shown().is_some(), first == promise);
    let two = one.clone().reads(second, fits);
    assert_eq!(two.promise(), &promise);
    if one.shown().is_some() {
        assert!(two == one);
    }
}

#[kani::proof]
fn proof_acctkey_001_nobody_is_let_in_without_an_equal_number_in_time() {
    let (promise, shown): (u8, u8) = (kani::any(), kani::any());
    let (same, now, expires): (bool, u64, u64) = (kani::any(), kani::any(), kani::any());
    let one = LettingIn::keeps(promise).reads(shown, |promise, shown| promise == shown);
    let let_in = one.may_let_in(same, now, expires);
    kani::cover!(let_in.is_some());
    kani::cover!(let_in.is_none());
    assert_eq!(let_in.is_some(), same && now < expires && promise == shown);
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_acctkey_022_no_more_answers_than_allowed_count_at_once() {
    let until: [u64; 3] = kani::any();
    let now = kani::any();
    let most: usize = kani::any();
    let may = may_answer(until, now, most);
    kani::cover!(may);
    kani::cover!(!may && most > 0);
    let counted = until.iter().filter(|until| now < **until).count();
    assert_eq!(may, counted + 1 <= most);
}
