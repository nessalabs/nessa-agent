use crate::agent_warm_up::domain::RuntimeFingerprint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpEffect {
    AlreadyPrepared,
    Prepared,
    Failed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpLaunchOwnership {
    Released,
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpAuditDelivery {
    NotAttempted,
    Acknowledged,
    Rejected,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpCompletionRecordDelivery {
    Existing,
    Recorded,
    NotAttempted,
    ReadRejected,
    WriteRejected,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarmUpTerminal {
    runtime: RuntimeFingerprint,
    effect: WarmUpEffect,
    launch_ownership: WarmUpLaunchOwnership,
    audit_delivery: WarmUpAuditDelivery,
    completion_record_delivery: WarmUpCompletionRecordDelivery,
}

impl WarmUpTerminal {
    pub(super) fn new(
        runtime: RuntimeFingerprint,
        effect: WarmUpEffect,
        launch_ownership: WarmUpLaunchOwnership,
        audit_delivery: WarmUpAuditDelivery,
        completion_record_delivery: WarmUpCompletionRecordDelivery,
    ) -> Self {
        Self {
            runtime,
            effect,
            launch_ownership,
            audit_delivery,
            completion_record_delivery,
        }
    }

    pub(super) fn runtime(&self) -> &RuntimeFingerprint {
        &self.runtime
    }

    pub const fn effect(&self) -> WarmUpEffect {
        self.effect
    }

    pub const fn launch_ownership(&self) -> WarmUpLaunchOwnership {
        self.launch_ownership
    }

    pub const fn audit_delivery(&self) -> WarmUpAuditDelivery {
        self.audit_delivery
    }

    pub const fn completion_record_delivery(&self) -> WarmUpCompletionRecordDelivery {
        self.completion_record_delivery
    }
}
