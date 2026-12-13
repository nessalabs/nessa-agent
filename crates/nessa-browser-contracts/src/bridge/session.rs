//! One read's stored outcome and the baseline a later diff compares.

use std::collections::BTreeMap;

use super::{
    present_against, settle, EffectAttempt, EffectOutcome, EffectRecord, PageCapture, ReadResult,
    ReadShape, Refusal, ScreenshotResult,
};
use crate::identity::{DocumentToken, RequestId, TabId};

/// What a read attempt became, before it is stored.
pub enum ReadFinish<'a> {
    /// The page was read. The baseline advances only when this is stored as `Ok`.
    Page(&'a PageCapture),
    /// The read did not run.
    Refused(Refusal),
    /// The answer was lost. The baseline stays.
    Unconfirmed,
}

/// Stored reads and the last delivered page of each tab.
#[derive(Debug, Default)]
pub struct ReadMemory {
    baselines: BTreeMap<TabId, PageCapture>,
    settled: BTreeMap<RequestId, EffectRecord<ReadResult>>,
}

impl ReadMemory {
    /// Empty memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// The outcome already stored for `request`, if this id was finished.
    pub fn outcome(&self, request: &RequestId) -> Option<EffectOutcome<ReadResult>> {
        self.settled
            .get(request)
            .map(|record| record.outcome().clone())
    }

    /// The last page delivered as `Ok` for `tab`.
    pub fn baseline(&self, tab: TabId) -> Option<&PageCapture> {
        self.baselines.get(&tab)
    }

    /// Store `attempt` for `request`, or return the outcome already stored.
    ///
    /// A repeat does not change the baseline. A refusal or a lost answer does
    /// not either. Only a newly stored `Ok` replaces that tab's baseline.
    pub fn finish(
        &mut self,
        request: &RequestId,
        tab: TabId,
        document: DocumentToken,
        shape: ReadShape,
        attempt: ReadFinish<'_>,
    ) -> EffectOutcome<ReadResult> {
        if let Some(existing) = self.outcome(request) {
            return existing;
        }
        let (stored, advance) = match attempt {
            ReadFinish::Page(capture) => {
                let body = present_against(document, shape, capture, self.baselines.get(&tab));
                (EffectAttempt::Delivered(body), Some(capture.clone()))
            }
            ReadFinish::Refused(reason) => (EffectAttempt::Refused(reason), None),
            ReadFinish::Unconfirmed => (EffectAttempt::Unconfirmed { ran: false }, None),
        };
        let record = settle(None, request, stored);
        let outcome = record.outcome().clone();
        if matches!(outcome, EffectOutcome::Ok { .. }) {
            if let Some(capture) = advance {
                self.baselines.insert(tab, capture);
            }
        }
        self.settled.insert(request.clone(), record);
        outcome
    }
}

/// What a screenshot attempt became, before it is stored.
pub enum ShotFinish {
    /// The image was taken.
    Image(ScreenshotResult),
    /// The shot did not run.
    Refused(Refusal),
    /// The answer was lost.
    Unconfirmed,
}

/// Stored screenshot outcomes. A repeat returns the stored image and does not take another.
#[derive(Debug, Default)]
pub struct ShotMemory {
    settled: BTreeMap<RequestId, EffectRecord<ScreenshotResult>>,
}

impl ShotMemory {
    /// Empty memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// The outcome already stored for `request`, if this id was finished.
    pub fn outcome(&self, request: &RequestId) -> Option<EffectOutcome<ScreenshotResult>> {
        self.settled
            .get(request)
            .map(|record| record.outcome().clone())
    }

    /// Store `attempt` for `request`, or return the outcome already stored.
    pub fn finish(
        &mut self,
        request: &RequestId,
        attempt: ShotFinish,
    ) -> EffectOutcome<ScreenshotResult> {
        if let Some(existing) = self.settled.get(request) {
            return existing.outcome().clone();
        }
        let stored = match attempt {
            ShotFinish::Image(image) => EffectAttempt::Delivered(image),
            ShotFinish::Refused(reason) => EffectAttempt::Refused(reason),
            ShotFinish::Unconfirmed => EffectAttempt::Unconfirmed { ran: false },
        };
        let record = settle(None, request, stored);
        let outcome = record.outcome().clone();
        self.settled.insert(request.clone(), record);
        outcome
    }
}
