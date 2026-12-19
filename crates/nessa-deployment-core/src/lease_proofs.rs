use crate::{trusted_ttl, IdentityError, LeaseBelief, LeaseKeepAlive, LeaseStateCore};

#[kani::proof]
fn proof_lease_belief_window_and_monotonic_renewal() {
    let s0: u64 = kani::any();
    let s1: u64 = kani::any();
    let s2: u64 = kani::any();
    let ttl: u64 = kani::any();
    let now: u64 = kani::any();

    let trusted = trusted_ttl(ttl);
    assert!(trusted <= ttl);
    if ttl >= 5 {
        assert!(trusted < ttl);
    }

    let b0 = LeaseBelief::granted(s0, ttl);
    let b1 = b0.renewed(s1);
    assert!(b1.until() >= b0.until());

    let b12 = b0.renewed(s1).renewed(s2);
    let b21 = b0.renewed(s2).renewed(s1);
    assert_eq!(b12, b21);

    let holds = b0.holds_at(now);
    assert_eq!(holds, now < b0.until());

    let next_renew = b0.next_renewal(s0);
    assert!(next_renew <= b0.until());

    kani::cover!(ttl == 0);
    kani::cover!(ttl >= 5);
    kani::cover!(s1 < s0);
    kani::cover!(s1 > s0);
    kani::cover!(holds);
    kani::cover!(!holds);
}

#[kani::proof]
fn proof_lease_single_leader_per_term_and_fencing() {
    let initial_epoch: u64 = kani::any();
    let r1: u8 = kani::any();
    let r2: u8 = kani::any();
    kani::assume(r1 != r2);

    let t1: u64 = kani::any();
    let ttl: u64 = kani::any();
    let t2: u64 = kani::any();
    let t3: u64 = kani::any();

    let mut lease = LeaseStateCore::<u8>::from_parts(initial_epoch, None);
    let acquired = lease.acquire(r1, t1, ttl);

    if initial_epoch == u64::MAX {
        assert!(matches!(acquired, Err(IdentityError::Exhausted { .. })));
        assert_eq!(lease.epoch(), u64::MAX);
        assert_eq!(lease.active_holder(t1), None);
        kani::cover!(true);
        return;
    }

    let e1 = acquired
        .expect("epoch < u64::MAX must succeed")
        .expect("free lease must be granted");
    assert_eq!(e1.get(), initial_epoch + 1);

    let deadline = t1.saturating_add(ttl);
    if t2 < deadline {
        // Active lease: single leader per term.
        assert!(lease.holds(&r1, e1, t2));
        assert!(!lease.holds(&r2, e1, t2));
        assert_eq!(lease.active_holder(t2), Some(&r1));

        // Second replica cannot acquire, cannot release, and keep_alive reports Lost(Some(r1)).
        assert!(matches!(lease.acquire(r2, t2, ttl), Ok(None)));
        assert!(!lease.release(&r2, e1));
        assert_eq!(
            lease.keep_alive(&r2, e1, t2, ttl),
            LeaseKeepAlive::Lost { holder: Some(r1) }
        );
        assert!(lease.holds(&r1, e1, t2));
        kani::cover!(true);
    }

    if t3 >= deadline {
        // After expiry, r1 no longer holds the lease and keep_alive reports Expired.
        assert!(!lease.holds(&r1, e1, t3));
        assert_eq!(
            lease.keep_alive(&r1, e1, t3, ttl),
            LeaseKeepAlive::Expired {
                overdue: t3 - deadline
            }
        );

        // r2 can take over with a strictly higher epoch if not exhausted.
        if e1.get() < u64::MAX {
            let e2 = lease
                .acquire(r2, t3, ttl)
                .expect("epoch < u64::MAX must succeed")
                .expect("expired lease must allow takeover");
            assert!(e2 > e1);
            assert_eq!(e2.get(), e1.get() + 1);
            // Deposed r1 cannot release r2's lease.
            assert!(!lease.release(&r1, e1));
            if ttl > 0 && t3 < u64::MAX {
                assert!(lease.holds(&r2, e2, t3));
                assert_eq!(
                    lease.keep_alive(&r1, e1, t3, ttl),
                    LeaseKeepAlive::Lost { holder: Some(r2) }
                );
            }
            kani::cover!(true);
        }
    }

    kani::cover!(initial_epoch == 0);
}

#[kani::proof]
fn proof_recreate_if_free_fencing_and_no_overflow() {
    let initial_epoch: u64 = kani::any();
    let floor: u64 = kani::any();
    let r1: u8 = kani::any();
    let t_acq: u64 = kani::any();
    let ttl: u64 = kani::any();
    let t_rec: u64 = kani::any();

    let mut lease = LeaseStateCore::<u8>::from_parts(initial_epoch, None);
    let granted = lease.acquire(r1, t_acq, ttl);
    let cur_epoch = lease.epoch();

    let res = lease.recreate_if_free(floor, t_rec);
    if granted.is_ok() && t_rec < t_acq.saturating_add(ttl) {
        assert!(matches!(res, Ok(None)));
        assert_eq!(lease.epoch(), cur_epoch);
        kani::cover!(true);
    } else if cur_epoch.max(floor) == u64::MAX {
        assert!(matches!(res, Err(IdentityError::Exhausted { .. })));
        assert_eq!(lease.epoch(), cur_epoch);
        kani::cover!(true);
    } else {
        let (_, next) = res
            .expect("below u64::MAX must succeed")
            .expect("free lease must allow recreate");
        assert!(next.get() > cur_epoch);
        assert!(next.get() > floor);
        assert_eq!(lease.active_holder(t_rec), None);
        kani::cover!(true);
    }
}
