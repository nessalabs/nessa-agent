use nessa_timer::clock::Instant;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

pub const RECHECKS_PER_WINDOW: usize = 6;
pub const RECHECK_WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct RecheckBudget {
    taken: Mutex<VecDeque<Instant>>,
}

impl RecheckBudget {
    pub fn take(&self, now: Instant) -> Result<(), Duration> {
        let mut taken = self.taken.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while taken
            .front()
            .is_some_and(|first| now.saturating_duration_since(*first) >= RECHECK_WINDOW)
        {
            taken.pop_front();
        }
        if taken.len() < RECHECKS_PER_WINDOW {
            taken.push_back(now);
            return Ok(());
        }
        let first = *taken.front().expect("a full window holds a first");
        Err(RECHECK_WINDOW.saturating_sub(now.saturating_duration_since(first)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_runupd_009_six_in_a_minute_then_the_wait_until_the_oldest_leaves() {
        let budget = RecheckBudget::default();
        let start = nessa_timer::clock::now();
        for second in 0..RECHECKS_PER_WINDOW as u64 {
            assert_eq!(budget.take(start + Duration::from_secs(second * 5)), Ok(()));
        }
        let late = start + Duration::from_secs(40);
        assert_eq!(budget.take(late), Err(Duration::from_secs(20)));
        assert_eq!(budget.take(late), Err(Duration::from_secs(20)));
        assert_eq!(budget.take(start + RECHECK_WINDOW), Ok(()));
        assert_eq!(
            budget.take(start + RECHECK_WINDOW),
            Err(Duration::from_secs(5))
        );
        assert_eq!(budget.take(start + Duration::from_secs(125)), Ok(()));
    }

    #[test]
    fn spec_runupd_009_a_refused_take_spends_nothing() {
        let budget = RecheckBudget::default();
        let start = nessa_timer::clock::now();
        for _ in 0..RECHECKS_PER_WINDOW {
            budget.take(start).unwrap();
        }
        for offset in 1..50 {
            assert!(budget.take(start + Duration::from_secs(offset)).is_err());
        }
        for _ in 0..RECHECKS_PER_WINDOW {
            assert_eq!(budget.take(start + RECHECK_WINDOW), Ok(()));
        }
    }
}
