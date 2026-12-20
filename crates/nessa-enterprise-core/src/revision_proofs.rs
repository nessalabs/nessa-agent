use crate::revision::{Milliseconds, Revision, MAX_REVISION};

#[kani::proof]
fn proof_revision_bounds_and_monotonic_next() {
    let raw: u64 = kani::any();
    let parsed = Revision::new(raw);
    assert_eq!(parsed.is_some(), (1..=MAX_REVISION).contains(&raw));
    if let Some(rev) = parsed {
        assert_eq!(rev.get(), raw);
        let next = rev.next();
        assert_eq!(next.is_some(), raw < MAX_REVISION);
        if let Some(next) = next {
            assert!(next > rev);
            assert_eq!(next.get(), raw + 1);
            assert!(next.get() <= MAX_REVISION);
        }
    }
    kani::cover!(raw == 0);
    kani::cover!(raw == 1);
    kani::cover!(raw == MAX_REVISION);
    kani::cover!(raw > MAX_REVISION);
}

#[kani::proof]
fn proof_milliseconds_bounds() {
    let raw: u64 = kani::any();
    let parsed = Milliseconds::new(raw);
    assert_eq!(parsed.is_some(), raw <= MAX_REVISION);
    if let Some(ms) = parsed {
        assert_eq!(ms.get(), raw);
    }
    kani::cover!(raw == 0);
    kani::cover!(raw == MAX_REVISION);
    kani::cover!(raw > MAX_REVISION);
}
