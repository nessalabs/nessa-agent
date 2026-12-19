use crate::placement::{
    select_weighted_index, should_apply_epoch, DeploymentFencing, PlacementEpoch,
};

#[derive(Clone, Copy)]
enum SingleOp {
    Place { cell: u8, epoch: PlacementEpoch },
    Remove { epoch: PlacementEpoch },
}

fn apply_op(state: &mut DeploymentFencing<u8>, op: SingleOp) -> bool {
    match op {
        SingleOp::Place { cell, epoch } => state.apply_placed(cell, epoch),
        SingleOp::Remove { epoch } => state.apply_removed(epoch),
    }
}

fn any_op() -> SingleOp {
    let raw: u64 = kani::any();
    kani::assume(raw >= 1);
    let epoch = PlacementEpoch::new(raw).unwrap();
    if kani::any() {
        SingleOp::Place {
            cell: kani::any(),
            epoch,
        }
    } else {
        SingleOp::Remove { epoch }
    }
}

fn op_epoch(op: SingleOp) -> PlacementEpoch {
    match op {
        SingleOp::Place { epoch, .. } | SingleOp::Remove { epoch } => epoch,
    }
}

#[kani::proof]
fn proof_deployment_fencing_monotonic_idempotent_and_commutative() {
    let op1 = any_op();
    let op2 = any_op();

    let mut s_ab = DeploymentFencing::<u8>::Unseen;
    let moved1 = apply_op(&mut s_ab, op1);
    assert!(moved1);
    assert_eq!(s_ab.epoch(), Some(op_epoch(op1)));

    // Redelivery is always a no-op (idempotent).
    let before_redeliver = s_ab;
    assert!(!apply_op(&mut s_ab, op1));
    assert_eq!(s_ab, before_redeliver);

    let before_op2 = s_ab;
    let moved2 = apply_op(&mut s_ab, op2);
    assert_eq!(moved2, should_apply_epoch(before_op2.epoch(), op_epoch(op2)));
    assert!(s_ab.epoch() >= before_op2.epoch());

    // For distinct epochs, delivery order does not matter (converges to newest epoch).
    if op_epoch(op1) != op_epoch(op2) {
        let mut s_ba = DeploymentFencing::<u8>::Unseen;
        apply_op(&mut s_ba, op2);
        apply_op(&mut s_ba, op1);
        assert_eq!(s_ab, s_ba);
    }

    kani::cover!(moved2 && matches!(op1, SingleOp::Place { .. }) && matches!(op2, SingleOp::Remove { .. }));
    kani::cover!(moved2 && matches!(op1, SingleOp::Remove { .. }) && matches!(op2, SingleOp::Place { .. }));
    kani::cover!(!moved2 && op_epoch(op2) < op_epoch(op1));
    kani::cover!(!moved2 && op_epoch(op2) == op_epoch(op1));
}

#[kani::proof]
fn proof_select_weighted_index_bounds_and_nonzero_weight() {
    let raw_weights: [u8; 4] = kani::any();
    let weights = [
        u16::from(raw_weights[0]),
        u16::from(raw_weights[1]),
        u16::from(raw_weights[2]),
        u16::from(raw_weights[3]),
    ];
    let pick_small: u16 = kani::any();
    let pick = u64::from(pick_small);

    let has_positive = weights[0] > 0 || weights[1] > 0 || weights[2] > 0 || weights[3] > 0;
    let chosen = select_weighted_index(&weights, pick);

    if has_positive {
        let idx = chosen.expect("positive total weight must select a replica");
        assert!(idx < weights.len());
        assert!(weights[idx] > 0);
    } else {
        assert_eq!(chosen, None);
    }

    // Explicit max-boundary check: no overflow at u16::MAX weights and u64::MAX pick.
    let max_weights = [0u16, u16::MAX, 0u16, u16::MAX];
    let max_idx = select_weighted_index(&max_weights, u64::MAX).expect("non-zero total");
    assert!(max_idx < max_weights.len() && max_weights[max_idx] > 0);

    kani::cover!(!has_positive);
    kani::cover!(has_positive && weights[0] == 0 && weights[1] > 0);
    kani::cover!(has_positive && pick_small == u16::MAX);
}
