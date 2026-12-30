use crate::domain::AwayError;
use nessa_timer::clock;
use std::future::Future;

pub(crate) async fn in_time<T>(
    until: Option<clock::Instant>,
    work: impl Future<Output = Result<T, AwayError>>,
) -> Result<T, AwayError> {
    let Some(until) = until else {
        return work.await;
    };
    let done = clock::timeout_at(until, work).await;
    done.unwrap_or_else(|_| Err(AwayError::Git("it took too long".into())))
}
