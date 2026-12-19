use crate::budget::{days_from_civil, CostMicros, LimitPeriod, UtcDay, DAY_MS};

fn boundary_offset_ms() -> u64 {
    match kani::any::<u8>() & 3 {
        0 => 0,
        1 => 1,
        2 => DAY_MS / 2,
        _ => DAY_MS - 1,
    }
}

#[kani::proof]
fn proof_cost_micros_arithmetic() {
    let a_raw: i64 = kani::any();
    let b_raw: i64 = kani::any();

    let a_opt = CostMicros::new(a_raw);
    kani::cover!(a_opt.is_some());
    kani::cover!(a_opt.is_none());
    assert_eq!(a_opt.is_some(), a_raw >= 0);

    let (Some(a), Some(b)) = (a_opt, CostMicros::new(b_raw)) else {
        return;
    };
    assert!(a.get() >= 0);
    assert!(b.get() >= 0);

    match a.checked_add(b) {
        Some(sum) => {
            kani::cover!(sum.get() > 0);
            assert!(sum.get() >= 0);
            assert!(sum.get() >= a.get());
            assert!(sum.get() >= b.get());
            assert_eq!(sum.get(), a.get() + b.get());
        }
        None => {
            kani::cover!(true);
            assert!(a.get() > i64::MAX - b.get());
        }
    }

    let over = a.over(b);
    assert!(over.get() >= 0);
    if a.get() > b.get() {
        kani::cover!(true);
        assert_eq!(over.get(), a.get() - b.get());
    } else {
        kani::cover!(a.get() == b.get());
        kani::cover!(a.get() < b.get());
        assert_eq!(over.get(), 0);
    }
}

#[kani::proof]
fn proof_utc_day_contiguity_and_no_panic() {
    let day_idx: u8 = kani::any();
    let offset_ms = boundary_offset_ms();
    let back: u64 = kani::any();

    let at_ms = u64::from(day_idx) * DAY_MS + offset_ms;
    let day = UtcDay::containing(at_ms);
    let start = day.start_ms();
    let end = day.end_ms();
    let next = day.next();
    let earlier = day.earlier(back);

    kani::cover!(offset_ms == 0);
    kani::cover!(offset_ms == DAY_MS - 1);
    kani::cover!(back > u64::from(day_idx));

    assert!(start <= at_ms);
    assert!(at_ms < end);
    assert_eq!(end, next.start_ms());
    assert_eq!(end - start, DAY_MS);
    assert_eq!(day.days_until(next), Some(1));
    assert_eq!(next.days_until(day), None);
    assert!(earlier <= day);
    assert!(earlier.days_until(day).is_some());

    assert_eq!(UtcDay::containing(u64::MAX).end_ms(), u64::MAX);
}

#[kani::proof]
fn proof_period_key_day_contiguity() {
    let day_idx: u8 = kani::any();
    let offset_ms = boundary_offset_ms();

    let at_ms = u64::from(day_idx) * DAY_MS + offset_ms;
    let key = LimitPeriod::Day.key(at_ms);
    let end = key.end_ms();

    kani::cover!(offset_ms == 0);
    kani::cover!(offset_ms == DAY_MS - 1);

    assert!(key.start_ms <= at_ms);
    assert!(at_ms < end);
    assert_eq!(end - key.start_ms, DAY_MS);
    assert_eq!(LimitPeriod::Day.key(end).start_ms, end);

    assert_eq!(LimitPeriod::Day.key(u64::MAX).end_ms(), u64::MAX);
    assert_eq!(LimitPeriod::Month.key(u64::MAX).end_ms(), u64::MAX);
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

#[kani::proof]
fn proof_period_key_month_contiguity() {
    let year: i64 = match kani::any::<u8>() & 3 {
        0 => 2000,
        1 => 2024,
        2 => 2025,
        _ => 2100,
    };
    let month: u32 = kani::any();
    kani::assume((1..=12).contains(&month));
    let raw_day: u32 = match kani::any::<u8>() % 6 {
        0 => 1,
        1 => 15,
        2 => 28,
        3 => 29,
        4 => 30,
        _ => 31,
    };
    let day = raw_day.min(days_in_month(year, month));
    let offset_ms = if kani::any::<bool>() { 0 } else { DAY_MS - 1 };

    let days = days_from_civil(year, month, day) as u64;
    let at_ms = days * DAY_MS + offset_ms;

    let key = LimitPeriod::Month.key(at_ms);
    let end = key.end_ms();
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let expected_start = days_from_civil(year, month, 1) as u64 * DAY_MS;
    let expected_end = days_from_civil(next_year, next_month, 1) as u64 * DAY_MS;

    kani::cover!(year == 2000 && month == 2 && day == 29);
    kani::cover!(year == 2024 && month == 2 && day == 29);
    kani::cover!(year == 2100 && month == 2 && day == 28);
    kani::cover!(month == 12 && day == 31 && offset_ms == DAY_MS - 1);
    kani::cover!(day == 1 && offset_ms == 0);

    assert_eq!(key.start_ms, expected_start);
    assert!(key.start_ms <= at_ms);
    assert!(at_ms < end);
    assert_eq!(end, expected_end);
}
