use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_conversation::application::ConversationError;
use nessa_gateway_follows::NotRead;
use std::time::Duration;

const TRANSIENT_RETRIES: u32 = 6;
const TRANSIENT_BACKOFF: Duration = Duration::from_millis(50);
const TRANSIENT_BACKOFF_CAP: Duration = Duration::from_millis(1000);

pub(super) fn retry_after(error: &ConversationError, attempt: u32) -> Option<Duration> {
    let transient = matches!(
        error,
        ConversationError::Storage(StorageError::ReadCapacity | StorageError::Busy)
    );
    backoff(transient, attempt)
}

pub(super) fn backoff(transient: bool, attempt: u32) -> Option<Duration> {
    if !transient || attempt >= TRANSIENT_RETRIES {
        return None;
    }
    Some((TRANSIENT_BACKOFF * 2u32.saturating_pow(attempt)).min(TRANSIENT_BACKOFF_CAP))
}

#[derive(Default)]
pub(super) struct Patience {
    tries: u32,
}

impl Patience {
    pub(super) fn later(&mut self, error: &ConversationError) -> Option<NotRead> {
        let Some(wait) = retry_after(error, self.tries) else {
            self.over();
            return None;
        };
        self.tries += 1;
        Some(NotRead::Later(wait))
    }

    pub(super) fn over(&mut self) {
        self.tries = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_without_a_storage_slot_is_tried_again_then_refused() {
        let busy = ConversationError::Storage(StorageError::Busy);
        let full = ConversationError::Storage(StorageError::ReadCapacity);
        assert_eq!(retry_after(&busy, 0), Some(TRANSIENT_BACKOFF));
        assert_eq!(retry_after(&full, 1), Some(TRANSIENT_BACKOFF * 2));
        assert_eq!(
            retry_after(&busy, TRANSIENT_RETRIES - 1),
            Some(TRANSIENT_BACKOFF_CAP)
        );
        assert_eq!(retry_after(&busy, TRANSIENT_RETRIES), None);
        assert_eq!(retry_after(&ConversationError::Unavailable, 0), None);
    }

    #[test]
    fn a_follow_comes_back_later_until_its_patience_ends_and_then_starts_afresh() {
        let busy = ConversationError::Storage(StorageError::Busy);
        let mut patience = Patience::default();
        for _ in 0..2 {
            while let Some(later) = patience.later(&busy) {
                assert!(matches!(later, NotRead::Later(_)));
                assert!(patience.tries <= 6);
            }
            assert_eq!(patience.tries, 0);
        }
        assert!(patience.later(&ConversationError::NotFound).is_none());
        assert!(patience.later(&busy).is_some());
        patience.over();
        assert_eq!(patience.tries, 0);
    }
}
