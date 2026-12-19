use crate::linked_work::{
    decide_cache_lookup, has_change_gap, next_rate_limit_until, CacheDecision, FencedCacheCore,
    HeldMeta, Refresh, SignInMark, MAX_CHANGES,
};

#[kani::proof]
#[kani::unwind(4)]
fn proof_generation_fence_rejects_stale_writes_and_bounds_cache() {
    let max_held: usize = kani::any();
    kani::assume(max_held <= 2);
    let mut cache = FencedCacheCore::<u8, u8, u8, 2>::new(max_held);

    let g1: u8 = kani::any();
    let k1: u8 = kani::any();
    let v1: u8 = kani::any();
    let k2: u8 = kani::any();
    let v2: u8 = kani::any();

    assert!(cache.try_write(Some(g1), g1, k1, v1));
    assert!(cache.try_write(Some(g1), g1, k2, v2));
    assert!(cache.len() <= max_held);
    assert!(cache.all_match_generation(g1));
    kani::cover!(max_held == 1 && cache.len() == 1 && k1 != k2);

    let live: Option<u8> = kani::any();
    let write_gen: u8 = kani::any();
    let k3: u8 = kani::any();
    let v3: u8 = kani::any();

    let accepted = cache.try_write(live, write_gen, k3, v3);
    assert!(cache.len() <= max_held);

    match live {
        None => {
            assert!(!accepted);
            assert!(cache.is_empty());
            kani::cover!(true);
        }
        Some(curr) if curr != write_gen => {
            assert!(!accepted);
            assert!(cache.all_match_generation(curr));
            kani::cover!(true);
        }
        Some(curr) => {
            assert!(accepted);
            assert!(cache.all_match_generation(curr));
            if max_held > 0 {
                assert_eq!(cache.get(&k3), Some((&v3, curr)));
                kani::cover!(true);
            }
        }
    }
}

#[kani::proof]
fn proof_cache_decision_and_budget_arithmetic_never_overflow() {
    let current_gen: Option<SignInMark> = kani::any();
    let expected_gen: SignInMark = kani::any();
    let now_ms: u64 = kani::any();
    let limited_until: u64 = kani::any();
    let held: Option<HeldMeta> = kani::any();
    let refresh: Refresh = kani::any();

    let decision = decide_cache_lookup(
        current_gen,
        expected_gen,
        now_ms,
        limited_until,
        held,
        refresh,
    );

    if current_gen != Some(expected_gen) {
        assert_eq!(decision, CacheDecision::SignedOut);
        kani::cover!(current_gen.is_none());
        kani::cover!(current_gen.is_some());
    } else {
        assert_ne!(decision, CacheDecision::SignedOut);
        kani::cover!(decision == CacheDecision::ServeFresh);
        kani::cover!(matches!(decision, CacheDecision::ServeStaleRateLimited { .. }));
        kani::cover!(matches!(decision, CacheDecision::RateLimited { .. }));
        kani::cover!(decision == CacheDecision::Fetch);
    }

    // Rate-limit deadline never overflows and is monotonic.
    let next_limit = next_rate_limit_until(limited_until, now_ms);
    assert!(next_limit >= limited_until);
    assert!(next_limit >= now_ms);
    kani::cover!(now_ms == u64::MAX && next_limit == u64::MAX);

    // Change-log gap check never overflows even at u64::MAX.
    let first_seq: Option<u64> = kani::any();
    let len: usize = kani::any();
    let after: u64 = kani::any();
    let gap = has_change_gap(first_seq, len, after);
    if len < MAX_CHANGES {
        assert!(!gap);
    }
    if after == u64::MAX {
        assert!(!gap);
        kani::cover!(first_seq.is_some() && len >= MAX_CHANGES);
    }
    kani::cover!(gap);
}
