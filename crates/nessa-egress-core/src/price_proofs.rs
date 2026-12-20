use crate::budget::CostMicros;
use crate::price::{micros, RateCard};
use crate::usage::{CacheTtl, InputBucket, TokenUsage};

fn any_ttl() -> CacheTtl {
    match kani::any::<u8>() & 3 {
        0 => CacheTtl::M5,
        1 => CacheTtl::M30,
        2 => CacheTtl::H1,
        _ => CacheTtl::H12,
    }
}

fn any_ceiling() -> Option<InputBucket> {
    if kani::any::<bool>() {
        if kani::any::<bool>() {
            Some(InputBucket::Uncached)
        } else {
            Some(InputBucket::CacheWrite(any_ttl()))
        }
    } else {
        None
    }
}

fn any_small_rate() -> u64 {
    u64::from(kani::any::<u8>() & 0x07)
}

fn any_small_rate_card() -> RateCard {
    RateCard {
        input: any_small_rate(),
        cache_read: any_small_rate(),
        cache_write: [
            kani::any::<bool>().then(any_small_rate),
            kani::any::<bool>().then(any_small_rate),
            kani::any::<bool>().then(any_small_rate),
            kani::any::<bool>().then(any_small_rate),
        ],
        output: any_small_rate(),
        server_tool_use: any_small_rate(),
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_rate_card_cost_pico_overflow_safe() {
    let card = RateCard {
        input: kani::any(),
        cache_read: 0,
        cache_write: [None, None, None, None],
        output: kani::any(),
        server_tool_use: 0,
    };
    let usage = TokenUsage {
        uncached_input: kani::any(),
        cache_read: 0,
        cache_write: [0; 4],
        unsplit_input: 0,
        unsplit_ceiling: None,
        output: kani::any(),
        reasoning: kani::any(),
        server_tool_uses: 0,
    };

    match card.cost_pico(&usage) {
        Some(pico) => {
            kani::cover!(pico == 0);
            kani::cover!(pico > 0);
            assert!(usage.is_well_formed());
            assert!(usage.input().is_some());
        }
        None => {
            kani::cover!(!usage.is_well_formed());
            kani::cover!(usage.is_well_formed());
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_rate_card_cost_pico_cache_unsplit_tools_overflow_safe() {
    let write_ttl = any_ttl();
    let mut card_writes = [None; 4];
    card_writes[write_ttl.index()] = kani::any::<bool>().then(|| kani::any());
    let card = RateCard {
        input: kani::any(),
        cache_read: kani::any(),
        cache_write: card_writes,
        output: 0,
        server_tool_use: kani::any(),
    };

    let mut usage_writes = [0u64; 4];
    usage_writes[write_ttl.index()] = kani::any();
    let ceiling = any_ceiling();
    let usage = TokenUsage {
        uncached_input: 0,
        cache_read: kani::any(),
        cache_write: usage_writes,
        unsplit_input: kani::any(),
        unsplit_ceiling: ceiling,
        output: 0,
        reasoning: 0,
        server_tool_uses: kani::any(),
    };

    match card.cost_pico(&usage) {
        Some(pico) => {
            kani::cover!(usage.cache_read > 0 && pico > 0);
            kani::cover!(usage_writes[write_ttl.index()] > 0 && pico > 0);
            kani::cover!(usage.unsplit_input > 0 && matches!(ceiling, Some(InputBucket::Uncached)));
            kani::cover!(
                usage.unsplit_input > 0 && matches!(ceiling, Some(InputBucket::CacheWrite(_)))
            );
            kani::cover!(usage.server_tool_uses > 0 && pico > 0);
            assert!(usage.is_well_formed());
            assert!(usage.input().is_some());
        }
        None => {
            kani::cover!(!usage.is_well_formed());
            kani::cover!(usage.is_well_formed() && usage.input().is_some());
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_rate_card_cost_pico_monotone() {
    let rate = || u64::from(kani::any::<u8>() & 0x07);
    let card = RateCard {
        input: rate(),
        cache_read: rate(),
        cache_write: [kani::any::<bool>().then(rate), None, None, None],
        output: rate(),
        server_tool_use: rate(),
    };
    let base = TokenUsage {
        uncached_input: rate(),
        cache_read: rate(),
        cache_write: [rate(), 0, 0, 0],
        unsplit_input: 0,
        unsplit_ceiling: None,
        output: rate(),
        reasoning: 0,
        server_tool_uses: rate(),
    };
    let mut larger = base;
    let delta = rate();
    match kani::any::<u8>() & 3 {
        0 => larger.uncached_input += delta,
        1 => larger.cache_read += delta,
        2 => larger.cache_write[0] += delta,
        _ => larger.output += delta,
    }

    if let (Some(p1), Some(p2)) = (card.cost_pico(&base), card.cost_pico(&larger)) {
        kani::cover!(p1 == 0);
        kani::cover!(p2 > p1);
        kani::cover!(p2 == p1 && p1 > 0);
        assert!(p2 >= p1);
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_rate_card_reservation_pico_overflow_safe_and_monotone() {
    let card = any_small_rate_card();
    let ttls = [any_ttl(), any_ttl()];

    let in1 = any_small_rate();
    let out1 = any_small_rate();
    let tool1 = any_small_rate();
    let delta = any_small_rate();
    let (in2, out2, tool2) = match kani::any::<u8>() % 3 {
        0 => (in1 + delta, out1, tool1),
        1 => (in1, out1 + delta, tool1),
        _ => (in1, out1, tool1 + delta),
    };

    let r1 = card.reservation_pico(&ttls, in1, out1, tool1);
    let r2 = card.reservation_pico(&ttls, in2, out2, tool2);

    kani::cover!(r1.is_none());
    if let (Some(p1), Some(p2)) = (r1, r2) {
        kani::cover!(p2 > p1);
        kani::cover!(p2 == p1);
        assert!(p2 >= p1);
    }

    let max_card = RateCard {
        input: u64::MAX,
        cache_read: u64::MAX,
        cache_write: [Some(u64::MAX); 4],
        output: u64::MAX,
        server_tool_use: u64::MAX,
    };
    assert_eq!(
        max_card.reservation(&[], u64::MAX, u64::MAX, u64::MAX),
        None
    );
}

#[kani::proof]
fn proof_micros_rounding_and_bounds() {
    let k: u8 = kani::any();
    let rem: u8 = kani::any();
    let p = u128::from(k) * 1_000_000 + u128::from(rem);
    let c = micros(p).unwrap();

    kani::cover!(p == 0);
    kani::cover!(rem > 0);
    kani::cover!(rem == 0 && k > 0);

    assert!(c.get() >= 0);
    if rem == 0 {
        assert_eq!(c.get(), i64::from(k));
    } else {
        assert_eq!(c.get(), i64::from(k) + 1);
    }
    assert_eq!(micros(0), Some(CostMicros::ZERO));
    assert_eq!(micros(u128::MAX), None);
}
