pub const SENT_AT_ONCE: usize = 6;
pub const THEN_EVERY_MS: u64 = 2 * 60 * 60 * 1000;
pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;

pub fn wait_ms(sent_in_last_day: usize, since_last_ms: u64) -> u64 {
    if sent_in_last_day < SENT_AT_ONCE {
        0
    } else {
        THEN_EVERY_MS.saturating_sub(since_last_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::{wait_ms, DAY_MS};

    const MOST_IN_A_DAY: usize = 18;

    #[test]
    fn spec_pagepub_025_one_who_never_stops_typing_leaves_room_for_a_press() {
        let minute = 60_000;
        let mut sent: Vec<u64> = Vec::new();
        for now in (0..4 * DAY_MS).step_by(5 * minute as usize) {
            sent.retain(|at| now - at < DAY_MS);
            let since = sent.last().map_or(u64::MAX, |last| now - last);
            if wait_ms(sent.len(), since) == 0 {
                sent.push(now);
            }
            assert!(sent.len() <= MOST_IN_A_DAY);
        }
        assert!(sent.len() > 10);
    }

    #[test]
    fn spec_pagepub_025_the_first_versions_of_a_day_go_at_once() {
        for sent in 0..6 {
            assert_eq!(wait_ms(sent, 0), 0);
        }
        assert_eq!(wait_ms(6, 0), super::THEN_EVERY_MS);
        assert_eq!(wait_ms(6, super::THEN_EVERY_MS), 0);
    }
}
