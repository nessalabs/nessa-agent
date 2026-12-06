//! A selected session borrows the retained cache. Each arm reloads the held
//! checkpoint, accepts one correlated page, then releases credit to the host.
use super::*;
use crate::protected::DeadlineStream;
use crate::read_only_sync::application::{driver::TranscriptCache, Cancellation};
use nessa_sync::replication::application::begin_pass_with_page;

/// A single enrolled, explicitly selected live conversation on a pinned channel.
/// Drop the subscription before using the same cache through another route.
pub struct RetainedLiveRecords<'a> {
    cache: &'a mut RetainedCache,
    session: CapabilityRecordSession<RecordIo<DeadlineStream>>,
    scope: Scope,
    ending: Arc<Stopping>,
    failure: Option<ReadFailure>,
}

/// The source's captured head and the position durable in the retained cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveRecordDelivery {
    /// Finite origin head captured for this page.
    pub head: u64,
    /// Last contiguous physical record committed to this retained cache.
    pub downloaded: u64,
    /// True only when the retained cache accepted and committed this page.
    pub advanced: bool,
}

impl RetainedCache {
    /// Select the bounded live carrier on an explicitly configured peer.
    /// A refusal never retries on another route. The budget covers the entire
    /// connection, including TLS, binding, waiting, and publication admission.
    pub fn open_live_records(
        &mut self,
        access: ReaderAccess<'_>,
        scope: &Scope,
        stop: Arc<ReadStop>,
        budget: Duration,
    ) -> Result<RetainedLiveRecords<'_>, ReadFailure> {
        let (io, ending) =
            self.select_record_carrier(access, scope, stop, budget, RecordCarrierMode::LivePage)?;
        let session = bind_record(io, scope)?;
        Ok(RetainedLiveRecords {
            cache: self,
            session,
            scope: scope.clone(),
            ending,
            failure: None,
        })
    }
}

impl RetainedLiveRecords<'_> {
    /// Arm exactly one page on this session. A healthy idle wait can return
    /// unchanged progress. An error retires the binding, including uncertainty
    /// about a local commit. A new session reads the actual durable position.
    pub fn retain_next(&mut self) -> Result<LiveRecordDelivery, ReadFailure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let result = self.read();
        if let Err(failure) = result {
            self.failure = Some(failure);
            let _ = self.session.close();
        }
        result
    }

    fn read(&mut self) -> Result<LiveRecordDelivery, ReadFailure> {
        let ending = &self.ending;
        let read = self.cache.retain_live_page(&self.session, &self.scope, || {
            let gate = ending.stop.publication_lock();
            if ending.stop.is_stopped() {
                return Err(ReadFailure::Stopped);
            }
            if ending.cancelled() {
                return Err(ReadFailure::Unreachable);
            }
            Ok(gate)
        });
        match read {
            Err(ReadFailure::Unreachable) if ending.stop.is_stopped() => Err(ReadFailure::Stopped),
            other => other,
        }
    }
}

impl RetainedCache {
    pub(super) fn retain_live_page<S: Read + Write, P>(
        &mut self,
        session: &CapabilityRecordSession<S>,
        scope: &Scope,
        claim: impl FnOnce() -> Result<P, ReadFailure>,
    ) -> Result<LiveRecordDelivery, ReadFailure> {
        let (mut auth, mut source) = session.live_parts();
        let claimed = Cell::new(false);
        let refusal = Cell::new(None);
        let result = {
            let mut records = self.cache.records_with_admission(|intent| {
                if intent.scope() != scope {
                    return Err(CacheError::Stale);
                }
                let permit = claim().map_err(|reason| {
                    refusal.set(Some(reason));
                    CacheError::Unavailable
                })?;
                claimed.set(true);
                Ok(permit)
            });
            let pass = begin_pass_with_page(
                scope,
                self.policy.suffix_page(),
                &mut auth,
                &mut source,
                &mut records,
            );
            let result = match pass {
                Ok(pass) => records
                    .observe_head(scope, pass.target())
                    .map(|()| LiveRecordDelivery {
                        head: pass.target(),
                        downloaded: pass.position(),
                        advanced: claimed.get(),
                    })
                    .map_err(RecordDriverCause::Cache),
                Err(error) => Err(RecordDriverCause::Core(error)),
            };
            result.map_err(|cause| RecordDriverError {
                cause,
                freshness_failure: records.mark_unknown(scope).err(),
                captured_check: None,
            })
        };
        result.map_err(|failure| {
            let local = self.cache.take_refusal();
            let error = joined_record_failure(failure, local.as_ref());
            if error == ReadFailure::CacheUncertain {
                error
            } else {
                refusal.get().unwrap_or(error)
            }
        })
    }

    pub(in crate::retained) fn retain_selected_live_pages<S: Read + Write, P>(
        transport: NativeTransport<S>,
        interrupt: Arc<dyn SessionInterrupt>,
        scope: &Scope,
        pages: std::num::NonZeroU8,
        open: impl FnOnce() -> Result<Self, ReadFailure>,
        claim: impl Fn() -> Result<P, ReadFailure>,
    ) -> Result<(u64, usize), ReadFailure> {
        let session = bind_record(
            RecordIo {
                transport,
                interrupt,
            },
            scope,
        )?;
        let result = (|| {
            let mut cache = open()?;
            let mut applied = 0;
            let mut remaining = pages.get();
            loop {
                let page = cache.retain_live_page(&session, scope, &claim)?;
                applied += usize::from(page.advanced);
                remaining -= 1;
                if !page.advanced || remaining == 0 {
                    return Ok((page.downloaded, applied));
                }
            }
        })();
        let _ = session.close();
        result
    }
}

impl Drop for RetainedLiveRecords<'_> {
    fn drop(&mut self) {
        let _ = self.session.close();
    }
}
