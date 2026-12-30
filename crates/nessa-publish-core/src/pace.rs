pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;

pub fn wait_ms(used_today: u64, most_a_day: u64, since_last_ms: u64) -> u64 {
    let at_once = most_a_day * 3 / 10;
    let left_for_presses = most_a_day.div_ceil(5);
    if used_today + left_for_presses >= most_a_day {
        DAY_MS
    } else if used_today < at_once {
        0
    } else {
        (DAY_MS / (most_a_day / 2).max(1)).saturating_sub(since_last_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::{wait_ms, DAY_MS};

    #[test]
    fn spec_pagepub_025_whatever_the_days_limit_a_fifth_is_left_for_presses() {
        for most in 0..=300 {
            for used in 0..=most + 2 {
                let may = wait_ms(used, most, u64::MAX) == 0;
                assert!(!may || (used + 1) * 5 <= most * 4 + 4, "{used} of {most}");
            }
        }
    }

    #[test]
    fn spec_pagepub_025_one_who_never_stops_typing_is_served_all_day() {
        for most in [20, 200] {
            let (mut used, mut last) = (0, None);
            for now in (0..DAY_MS).step_by(5 * 60_000) {
                let since = last.map_or(u64::MAX, |last| now - last);
                if wait_ms(used, most, since) == 0 {
                    used += 1;
                    last = Some(now);
                }
            }
            assert!(used * 2 > most, "{used} of {most}");
            assert!(used * 5 <= most * 4, "{used} of {most}");
            assert!(last > Some(DAY_MS / 2) || most == 200);
        }
    }

    #[test]
    fn spec_pagepub_025_the_first_versions_of_a_day_go_at_once() {
        assert!((0..6).all(|used| wait_ms(used, 20, 0) == 0));
        assert_eq!(wait_ms(6, 20, 0), DAY_MS / 10);
        assert_eq!(wait_ms(6, 20, DAY_MS / 10), 0);
    }
}
