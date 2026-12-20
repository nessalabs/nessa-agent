//! Pure voice-session lease deadline and auto-pick pause-restart arithmetic.

/// Duration of one renewable voice-session call lease (30 seconds).
pub const CALL_LEASE_DURATION_MS: u64 = 30_000;

/// Maximum lifetime of one minted voice-session call grant (1 hour).
pub const GRANT_LIFETIME_MS: u64 = 60 * 60 * 1_000;

/// Compute the renewed lease deadline at `now_ms`, never exceeding `grant_expires_at_ms` (`O(1)` time/space).
#[must_use]
pub const fn renew_deadline_ms(now_ms: u64, grant_expires_at_ms: u64) -> u64 {
    let candidate = now_ms.saturating_add(CALL_LEASE_DURATION_MS);
    if candidate < grant_expires_at_ms {
        candidate
    } else {
        grant_expires_at_ms
    }
}

/// Merge a stored pause-end timestamp with an expired-lease end timestamp monotonically (`O(1)` time/space).
#[must_use]
pub const fn effective_pause_end_ms(
    stored_pause_end_ms: Option<u64>,
    expired_lease_end_ms: Option<u64>,
) -> Option<u64> {
    match (stored_pause_end_ms, expired_lease_end_ms) {
        (Some(a), Some(b)) => Some(if a >= b { a } else { b }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Compute when auto-pick becomes due: `max(shown_at_ms, pause_end_ms) + wait_ms` (`O(1)` time/space).
#[must_use]
pub const fn auto_pick_due_ms(shown_at_ms: u64, pause_end_ms: Option<u64>, wait_ms: u64) -> u64 {
    let base = match pause_end_ms {
        Some(ended) if ended > shown_at_ms => ended,
        _ => shown_at_ms,
    };
    base.saturating_add(wait_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renew_deadline_respects_grant_ceiling() {
        assert_eq!(renew_deadline_ms(1_000, 100_000), 31_000);
        assert_eq!(renew_deadline_ms(90_000, 100_000), 100_000);
    }

    #[test]
    fn auto_pick_wait_restarts_in_full_after_pause_end() {
        assert_eq!(effective_pause_end_ms(Some(10), Some(50)), Some(50));
        assert_eq!(effective_pause_end_ms(Some(50), Some(10)), Some(50));
        assert_eq!(effective_pause_end_ms(None, Some(50)), Some(50));
        assert_eq!(auto_pick_due_ms(1_000, Some(50_000), 60_000), 110_000);
    }
}
