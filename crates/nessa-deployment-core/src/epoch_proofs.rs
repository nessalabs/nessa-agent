use crate::placement::{PlacementEpoch, PlacementValueError};
use crate::{Epoch, Fenced, IdentityError, Incarnation, ReplicaIdCore};

#[kani::proof]
fn proof_epoch_monotonic_and_fencing() {
    let raw: u64 = kani::any();
    let fence: u64 = kani::any();

    let parsed = Epoch::new(raw);
    assert_eq!(parsed.is_ok(), raw >= 1);

    if let Ok(epoch) = parsed {
        assert_eq!(epoch.get(), raw);

        let next = epoch.next();
        if raw < u64::MAX {
            let next_epoch = next.expect("raw < u64::MAX must have a successor");
            assert!(next_epoch > epoch);
            assert_eq!(next_epoch.get(), raw + 1);
        } else {
            assert!(matches!(next, Err(IdentityError::Exhausted { .. })));
        }

        let fenced = epoch.against(fence);
        if fence > raw {
            assert_eq!(fenced, Fenced::Deposed);
        } else {
            assert_eq!(fenced, Fenced::Holds);
        }
        kani::cover!(fenced == Fenced::Holds);
        kani::cover!(fenced == Fenced::Deposed);
    } else {
        assert!(matches!(parsed, Err(IdentityError::Zero { .. })));
    }

    kani::cover!(raw == 0);
    kani::cover!(raw == 1);
    kani::cover!(raw == u64::MAX);
}

#[kani::proof]
fn proof_incarnation_and_replica_restart_monotonic() {
    let slot: u8 = kani::any();
    let raw: u64 = kani::any();

    let parsed = Incarnation::new(raw);
    assert_eq!(parsed.is_ok(), raw >= 1);

    if let Ok(inc) = parsed {
        assert_eq!(inc.get(), raw);
        let replica = ReplicaIdCore::new(slot, inc);
        let restarted = replica.restarted();
        if raw < u64::MAX {
            let next_replica = restarted.expect("raw < u64::MAX must restart");
            assert_eq!(*next_replica.slot(), slot);
            assert!(next_replica.incarnation() > replica.incarnation());
            assert_eq!(next_replica.incarnation().get(), raw + 1);
        } else {
            assert!(matches!(restarted, Err(IdentityError::Exhausted { .. })));
        }
    } else {
        assert!(matches!(parsed, Err(IdentityError::Zero { .. })));
    }

    kani::cover!(raw == 0);
    kani::cover!(raw == 1);
    kani::cover!(raw == u64::MAX);
}

#[kani::proof]
fn proof_placement_epoch_monotonic_no_overflow() {
    let raw: u64 = kani::any();

    let parsed = PlacementEpoch::new(raw);
    assert_eq!(parsed.is_ok(), raw >= 1);

    if let Ok(epoch) = parsed {
        assert_eq!(epoch.get(), raw);
        let next = epoch.next();
        if raw < u64::MAX {
            let next_epoch = next.expect("raw < u64::MAX must have a successor");
            assert!(next_epoch > epoch);
            assert_eq!(next_epoch.get(), raw + 1);
        } else {
            assert_eq!(next, Err(PlacementValueError::EpochExhausted));
        }
    } else {
        assert_eq!(parsed, Err(PlacementValueError::ZeroEpoch));
    }

    kani::cover!(raw == 0);
    kani::cover!(raw == 1);
    kani::cover!(raw == u64::MAX);
}
