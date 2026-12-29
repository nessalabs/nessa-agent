use super::*;
use nessa_protocol::pairing::wire::{encode_record_carrier_accepted, encode_refused};

#[test]
fn only_an_explicit_selector_acceptance_admits_bind() {
    assert_eq!(
        accept_selection(Ok(encode_record_carrier_accepted().unwrap())),
        Ok(())
    );
    assert_eq!(
        accept_selection(Ok(encode_refused().unwrap())),
        Err(ReadFailure::Refused)
    );
    assert_eq!(accept_selection(Ok(Vec::new())), Err(ReadFailure::Protocol));
    for kind in [
        ErrorKind::UnexpectedEof,
        ErrorKind::ConnectionReset,
        ErrorKind::TimedOut,
    ] {
        assert_eq!(
            accept_selection(Err(NativeFrameError::Io(kind))),
            Err(ReadFailure::Unreachable)
        );
    }
}

#[test]
fn joined_page_result_retains_source_and_durable_failure_boundaries() {
    let classify = |cause, freshness_failure, local: Option<&CacheError>| {
        joined_record_failure(
            RecordDriverError {
                cause,
                freshness_failure,
                captured_check: None,
            },
            local,
        )
    };
    let id = |value: &str| crate::retained::Id::new(value).unwrap();
    let scope = |epoch| {
        Scope::new(
            id("receiver"),
            id("origin"),
            id("conversation"),
            id("incarnation"),
            id("schema"),
            id(epoch),
        )
    };
    for (cause, expected) in [
        (SyncError::Denied, ReadFailure::Refused),
        (SyncError::Unverifiable, ReadFailure::Unreachable),
        (SyncError::WrongAccessScope, ReadFailure::ResetRequired),
        (SyncError::Source(SourceError::Denied), ReadFailure::Refused),
        (
            SyncError::Source(SourceError::Unavailable),
            ReadFailure::Unreachable,
        ),
        (
            SyncError::Source(SourceError::Pruned),
            ReadFailure::ResetRequired,
        ),
        (
            SyncError::Source(SourceError::InvalidRequest),
            ReadFailure::Protocol,
        ),
        (
            SyncError::SourceBehindCheckpoint,
            ReadFailure::ResetRequired,
        ),
        (
            SyncError::Store(StoreError::ScopeMismatch {
                saved: Box::new(scope("epoch-1")),
                requested: Box::new(scope("epoch-2")),
            }),
            ReadFailure::ResetRequired,
        ),
        (
            SyncError::Store(StoreError::Uncertain),
            ReadFailure::CacheUncertain,
        ),
        (SyncError::Store(StoreError::Stale), ReadFailure::Cache),
    ] {
        assert_eq!(
            classify(RecordDriverCause::Core(cause), None, None),
            expected
        );
    }
    assert_eq!(
        classify(
            RecordDriverCause::Core(SyncError::Denied),
            Some(CacheError::Uncertain),
            None
        ),
        ReadFailure::CacheUncertain
    );
    assert_eq!(
        classify(
            RecordDriverCause::Core(SyncError::Store(StoreError::Failed)),
            None,
            Some(&CacheError::Quota)
        ),
        ReadFailure::Quota
    );
}

#[test]
fn bind_preserves_authoritative_status_but_never_guesses_a_stop() {
    for (status, expected) in [
        (SourceError::Denied, ReadFailure::Refused),
        (SourceError::IdentityChanged, ReadFailure::ResetRequired),
        (SourceError::Pruned, ReadFailure::ResetRequired),
        (SourceError::Unavailable, ReadFailure::Unreachable),
    ] {
        assert_eq!(bind_failure(RecordSessionError::Source(status)), expected);
    }
    assert_eq!(
        bind_failure(RecordSessionError::Closed),
        ReadFailure::Unreachable
    );
    for kind in [
        ErrorKind::UnexpectedEof,
        ErrorKind::ConnectionReset,
        ErrorKind::TimedOut,
    ] {
        assert_eq!(
            bind_failure(RecordSessionError::Io(Error::from(kind))),
            ReadFailure::Unreachable
        );
    }
}
