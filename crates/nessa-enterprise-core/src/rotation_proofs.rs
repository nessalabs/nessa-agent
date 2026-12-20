use crate::rotation::{can_rotate, is_behind_rotations, AuthorityRotationCore, CheckedChainCore};

#[kani::proof]
fn proof_can_rotate_invariants() {
    let pinned_key: u8 = kani::any();
    let dropped_key: u8 = kani::any();
    kani::assume(pinned_key != dropped_key);
    let rot: AuthorityRotationCore<u8> = kani::any();

    let allowed = can_rotate(&rot, |k| *k == pinned_key, |k| *k == dropped_key);

    if rot.from == rot.to {
        assert!(!allowed);
    }
    if rot.to == dropped_key {
        assert!(!allowed);
    }
    if rot.from != pinned_key {
        assert!(!allowed);
    }
    assert_eq!(
        allowed,
        rot.from == pinned_key && rot.to != pinned_key && rot.to != dropped_key
    );

    kani::cover!(allowed);
    kani::cover!(!allowed && rot.from == rot.to && rot.from == pinned_key);
    kani::cover!(!allowed && rot.from == pinned_key && rot.to == dropped_key);
    kani::cover!(!allowed && rot.from != pinned_key);
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_behind_rotations_requires_linked_verified_unknown_chain() {
    let known_a: u8 = kani::any();
    let known_b: u8 = kani::any();
    let r0: AuthorityRotationCore<u8> = kani::any();
    let c0: bool = kani::any();
    let r1: AuthorityRotationCore<u8> = kani::any();
    let c1: bool = kani::any();
    let last_signed_view: bool = kani::any();
    let len: u8 = kani::any();
    kani::assume(len <= 2);

    let all = [(r0, c0), (r1, c1)];
    let rotations: &[(AuthorityRotationCore<u8>, bool)] = match len {
        0 => &[],
        1 => &all[..1],
        _ => &all[..2],
    };
    let chain = CheckedChainCore {
        rotations,
        last_signed_view,
    };
    let is_known = |k: &u8| *k == known_a || *k == known_b;
    let behind = is_behind_rotations(&chain, is_known);

    if len == 0 || !last_signed_view {
        assert!(!behind);
    }
    if len == 2 && r0.to != r1.from {
        assert!(!behind);
    }
    if behind {
        for (rot, checks) in rotations {
            assert!(*checks);
            assert!(!is_known(&rot.from));
            assert!(!is_known(&rot.to));
        }
    }

    kani::cover!(behind && len == 1);
    kani::cover!(behind && len == 2);
    kani::cover!(!behind && len == 0);
    kani::cover!(!behind && len == 2 && r0.to != r1.from && c0 && c1 && last_signed_view);
    kani::cover!(!behind && len == 1 && !c0 && last_signed_view);
    kani::cover!(!behind && len == 1 && c0 && !last_signed_view);
    kani::cover!(!behind && len == 1 && c0 && last_signed_view && is_known(&r0.from));
}
