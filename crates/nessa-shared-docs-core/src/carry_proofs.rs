use crate::carry::{Carry, Next, Welcome};

fn any_welcome() -> Welcome {
    Welcome {
        generation: kani::any(),
        start_over: kani::any(),
        saved: kani::any(),
        after: kani::any(),
        head: kani::any(),
    }
}

fn step(carry: &mut Carry) {
    match kani::any::<u8>() % 9 {
        0 => {
            let _refused = carry.joined(any_welcome());
        }
        1 => {
            carry.loaded(kani::any());
        }
        2 => {
            carry.dealt(kani::any());
        }
        3 => {
            carry.made();
        }
        4 => {
            carry.sent();
        }
        5 => carry.answered(),
        6 => carry.not_placed(),
        7 => carry.lost(),
        _ => carry.forget(),
    }
}

fn any_carry() -> Carry {
    let mut carry = Carry::any_for_proofs();
    kani::assume(carry.is_valid());
    kani::cover!(carry.must_replace().is_some());
    kani::cover!(carry.must_send());
    kani::cover!(carry.may_make());
    if kani::any() {
        carry.lost();
    }
    carry
}

#[kani::proof]
fn proof_shareddoc_004_every_event_keeps_the_state_valid() {
    assert!(Carry::new().is_valid());
    let mut carry = any_carry();
    step(&mut carry);
    assert!(carry.is_valid());
}

#[kani::proof]
fn proof_shareddoc_004_numbers_are_taken_one_at_a_time() {
    let mut carry = any_carry();
    let before = carry.place();
    let order: u64 = kani::any();
    if carry.next(order) == Next::Deal {
        assert!(carry.dealt(kani::any()));
        let after = carry.place().map(|place| place.order);
        kani::cover!(true);
        assert_eq!(after, Some(order));
        assert_eq!(before.map(|place| place.order + 1), Some(order));
        assert_eq!(carry.next(order), Next::Known);
    }
}

#[kani::proof]
fn proof_shareddoc_004_one_change_waits_and_only_when_caught_up() {
    let mut carry = any_carry();
    if carry.made() {
        kani::cover!(true);
        assert!(!carry.made() && carry.must_replace().is_none());
        assert!(carry.sent());
        assert!(!carry.sent() && !carry.made());
        carry.lost();
        assert!(!carry.must_send() && !carry.made() && carry.waits_for_answer());
        carry.answered();
        assert!(!carry.waits_for_answer());
    }
}

#[kani::proof]
fn proof_shareddoc_004_what_does_not_fit_stops_saving_and_sending() {
    let mut carry = any_carry();
    if carry.dealt(false) {
        kani::cover!(true);
        carry.dealt(true);
        assert!(carry.may_save().is_none() && !carry.may_make());
    }
    if let Some(through) = carry.may_save() {
        kani::cover!(true);
        assert_eq!(carry.place().map(|place| place.order), Some(through));
        assert!(carry.must_replace().is_none());
    }
}

#[kani::proof]
fn proof_shareddoc_004_another_generation_starts_over() {
    let mut carry = any_carry();
    let before = carry.place();
    let welcome = any_welcome();
    let held_it = before.is_some_and(|place| place.generation == welcome.generation);
    if let Ok(joined) = carry.joined(welcome) {
        assert_eq!(joined.start_over, welcome.start_over || !held_it);
        kani::cover!(joined.start_over);
        kani::cover!(!joined.start_over);
        let order = carry.place().map(|place| place.order);
        let held = before
            .filter(|_| !joined.start_over)
            .map_or(0, |place| place.order);
        if joined.start_over {
            assert!(!carry.waits_for_answer());
        }
        if joined.load {
            assert_eq!(order, Some(held));
        } else {
            assert_eq!(order, Some(welcome.after));
            kani::cover!(held != welcome.after);
            assert!(held == welcome.after || (held == 0 && welcome.generation > 1));
        }
    }
}
