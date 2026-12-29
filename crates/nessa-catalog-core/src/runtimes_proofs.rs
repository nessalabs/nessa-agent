use crate::runtimes::{
    evaluate_band, tighten_min_version, update_target, validate_band_bounds, BandFit,
    BandTightenError, SemverCore, UpdateTarget, MAX_BLOCKED_VERSIONS,
};
use std::cmp::Ordering;

#[kani::proof]
fn proof_semver_total_order_reflexive_antisymmetric_transitive() {
    let a: SemverCore = kani::any();
    let b: SemverCore = kani::any();
    let c: SemverCore = kani::any();

    assert_eq!(a.cmp(&a), Ordering::Equal);
    assert!(a <= a);
    assert!(a >= a);

    assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
    if a <= b && b <= a {
        assert_eq!(a, b);
    }

    assert!(a <= b || b <= a);

    if a <= b && b <= c {
        assert!(a <= c);
    }
    if a < b && b < c {
        assert!(a < c);
    }

    if a.major == b.major
        && a.minor == b.minor
        && a.patch == b.patch
        && a.prerelease.is_none()
        && b.prerelease.is_some()
    {
        assert!(a > b);
    }

    kani::cover!(a < b);
    kani::cover!(a == b);
    kani::cover!(a > b);
    kani::cover!(a < b && b < c);
    kani::cover!(
        a.major == b.major
            && a.minor == b.minor
            && a.patch == b.patch
            && a.prerelease.is_none()
            && b.prerelease.is_some()
    );
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_band_evaluation_ordering_and_blocking() {
    let min: SemverCore = kani::any();
    let max_tested: SemverCore = kani::any();
    kani::assume(validate_band_bounds(&min, &max_tested, 3));

    let enforce_max_tested: bool = kani::any();
    let blocked: [SemverCore; 3] = kani::any();
    let v1: SemverCore = kani::any();
    let v2: SemverCore = kani::any();

    let fit1 = evaluate_band(&min, &max_tested, enforce_max_tested, &blocked, &v1);
    let fit2 = evaluate_band(&min, &max_tested, enforce_max_tested, &blocked, &v2);

    if blocked.contains(&v1) {
        assert_eq!(fit1, BandFit::Blocked);
        assert!(!fit1.allows());
    } else if v1 < min {
        assert_eq!(fit1, BandFit::Below);
        assert!(!fit1.allows());
    } else if v1 > max_tested {
        if enforce_max_tested {
            assert_eq!(fit1, BandFit::AboveEnforced);
            assert!(!fit1.allows());
        } else {
            assert_eq!(fit1, BandFit::AboveTested);
            assert!(fit1.allows());
        }
    } else {
        assert_eq!(fit1, BandFit::InBand);
        assert!(fit1.allows());
    }

    if !blocked.contains(&v1) && !blocked.contains(&v2) && v1 <= v2 {
        if fit1 != BandFit::Below {
            assert_ne!(fit2, BandFit::Below);
        }
        if !matches!(fit2, BandFit::AboveTested | BandFit::AboveEnforced) {
            assert!(!matches!(
                fit1,
                BandFit::AboveTested | BandFit::AboveEnforced
            ));
        }
    }

    kani::cover!(fit1 == BandFit::Blocked);
    kani::cover!(fit1 == BandFit::Below);
    kani::cover!(fit1 == BandFit::InBand);
    kani::cover!(fit1 == BandFit::AboveTested);
    kani::cover!(fit1 == BandFit::AboveEnforced);
}

#[kani::proof]
fn proof_band_tightening_monotonicity_and_enforcement() {
    let current_min: SemverCore = kani::any();
    let max_tested: SemverCore = kani::any();
    kani::assume(current_min <= max_tested);
    let enforce_max_tested: bool = kani::any();
    let tightening_min: Option<SemverCore> = kani::any();

    let result = tighten_min_version(
        &current_min,
        &max_tested,
        enforce_max_tested,
        tightening_min.as_ref(),
    );

    match result {
        Ok(next_min) => {
            assert!(next_min >= current_min);
            if let Some(req) = tightening_min {
                assert!(next_min >= req);
            }
            if enforce_max_tested {
                assert!(next_min <= max_tested);
            }
        }
        Err(BandTightenError::MinExceedsMaxTested) => {
            assert!(enforce_max_tested);
            let req = tightening_min.expect("current_min <= max_tested so tightening must be Some");
            assert!(req > max_tested);
        }
        Err(BandTightenError::TooManyBlockedVersions) => {
            unreachable!("tighten_min_version does not touch blocked versions");
        }
    }

    let blocked_len: usize = kani::any();
    let valid_bounds = validate_band_bounds(&current_min, &max_tested, blocked_len);
    assert_eq!(valid_bounds, blocked_len <= MAX_BLOCKED_VERSIONS);

    kani::cover!(matches!(result, Ok(m) if m == current_min));
    kani::cover!(matches!(result, Ok(m) if m > current_min && m <= max_tested));
    kani::cover!(matches!(result, Ok(m) if m > max_tested));
    kani::cover!(matches!(result, Err(BandTightenError::MinExceedsMaxTested)));
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_update_target_is_newer_and_allowed() {
    let min: SemverCore = kani::any();
    let max_tested: SemverCore = kani::any();
    kani::assume(validate_band_bounds(&min, &max_tested, 3));
    let enforce_max_tested: bool = kani::any();
    let takes_version: bool = kani::any();
    let blocked: [SemverCore; 3] = kani::any();
    let version: SemverCore = kani::any();

    let target = update_target(
        &max_tested,
        enforce_max_tested,
        &blocked,
        takes_version,
        &version,
    );
    match target {
        UpdateTarget::Latest => assert!(!enforce_max_tested),
        UpdateTarget::Exactly(next) => {
            assert!(takes_version);
            assert!(*next > version);
            assert!(evaluate_band(&min, &max_tested, enforce_max_tested, &blocked, next).allows());
        }
        UpdateTarget::Nothing => assert!(enforce_max_tested),
    }

    kani::cover!(target == UpdateTarget::Latest);
    kani::cover!(matches!(target, UpdateTarget::Exactly(_)));
    kani::cover!(target == UpdateTarget::Nothing);
}
