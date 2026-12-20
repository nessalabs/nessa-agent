use std::sync::Arc;

use async_trait::async_trait;
use nessa_deployment_core::DeploymentId;
use nessa_protocol::sandbox_runner::{Hello, RefusedReason};

use super::{
    Asked, Clock, Created, Destroyed, EffectOutcome, EgressConnectionEvent, EgressDecisionEvent,
    InstanceState, Listed, ProviderCapabilities, ProviderKind, SandboxAction, SandboxAudit,
    SandboxAuditError, SandboxAuditEvent, SandboxError, SandboxProvider, SnapshotRequest,
    UploadEndedEvent,
};
use crate::domain::{InstanceKey, SandboxId, SandboxSpec, SandboxState, SnapshotRef};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WakePhase {
    ProviderStart,
    Hello,
    RunnerSetup,
    Restore,
    Dial,
    Adopt,
}

impl WakePhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::ProviderStart => "provider_start",
            Self::Hello => "hello",
            Self::RunnerSetup => "runner_setup",
            Self::Restore => "restore",
            Self::Dial => "dial",
            Self::Adopt => "adopt",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SandboxMeasure {
    Wake {
        provider: ProviderKind,
    },
    WakePhase {
        provider: ProviderKind,
        phase: WakePhase,
        millis: u64,
    },
    LostWake {
        provider: ProviderKind,
    },
    Awake {
        provider: ProviderKind,
        millis: u64,
    },
    Snapshot {
        provider: ProviderKind,
        bytes: u64,
    },
    SnapshotTaken {
        provider: ProviderKind,
        millis: u64,
    },
    OrphanSwept {
        provider: ProviderKind,
    },
    HelloRefused {
        provider: ProviderKind,
        reason: RefusedReason,
    },
}

pub fn refusal_label(reason: RefusedReason) -> &'static str {
    match reason {
        RefusedReason::ProtocolMismatch => "protocol_mismatch",
        RefusedReason::BadCredential => "bad_credential",
        RefusedReason::ForeignIncarnation => "foreign_incarnation",
        RefusedReason::ForeignGeneration => "foreign_generation",
        RefusedReason::Superseded => "superseded",
        RefusedReason::NotLeading => "not_leading",
        RefusedReason::Destroyed => "destroyed",
    }
}

pub fn hello_measures(provider: ProviderKind, hello: &Hello) -> Vec<SandboxMeasure> {
    if hello.adopted.is_some() {
        return Vec::new();
    }
    [
        (WakePhase::RunnerSetup, hello.timings.setup_ms),
        (WakePhase::Restore, hello.timings.restore_ms),
        (WakePhase::Dial, hello.timings.dial_ms),
    ]
    .into_iter()
    .map(|(phase, millis)| SandboxMeasure::WakePhase {
        provider,
        phase,
        millis,
    })
    .collect()
}

pub trait SandboxMeter: Send + Sync + 'static {
    fn measure(&self, measure: SandboxMeasure);
}

pub fn measures_of(
    event: &SandboxAuditEvent,
    provider: ProviderKind,
    now_ms: u64,
) -> Vec<SandboxMeasure> {
    let mut measures = Vec::new();
    if event.action == SandboxAction::SweepOrphan {
        if event
            .effect
            .as_ref()
            .is_some_and(|effect| effect.outcome == EffectOutcome::Confirmed)
        {
            measures.push(SandboxMeasure::OrphanSwept { provider });
        }
        return measures;
    }
    if event.effect.is_some() {
        return measures;
    }
    let before = event.before.as_ref();
    let Some(after) = event.after.as_ref() else {
        return measures;
    };
    let provider = after.provider;
    match (event.action, before.map(|record| record.state), after.state) {
        (SandboxAction::Wake, _, SandboxState::Waking { .. }) => {
            measures.push(SandboxMeasure::Wake { provider });
        }
        (
            SandboxAction::Admit,
            Some(SandboxState::Waking { asked_at_ms, .. }),
            SandboxState::Awake { since_ms, .. },
        ) => measures.push(SandboxMeasure::WakePhase {
            provider,
            phase: WakePhase::Hello,
            millis: since_ms.saturating_sub(asked_at_ms),
        }),
        (SandboxAction::WakeTimedOut, Some(SandboxState::Waking { .. }), _) => {
            measures.push(SandboxMeasure::LostWake { provider });
        }
        _ => {}
    }
    if let (Some(SandboxState::Awake { since_ms, .. }), false) = (
        before.map(|record| record.state),
        matches!(after.state, SandboxState::Awake { .. }),
    ) {
        measures.push(SandboxMeasure::Awake {
            provider,
            millis: now_ms.saturating_sub(since_ms),
        });
    }
    if let Some(snapshot) = after.snapshot.as_ref() {
        if before.and_then(|record| record.snapshot.as_ref()) != Some(snapshot) {
            measures.push(SandboxMeasure::Snapshot {
                provider,
                bytes: snapshot.bytes,
            });
        }
    }
    measures
}

pub struct MeteredAudit<A> {
    inner: A,
    meter: Arc<dyn SandboxMeter>,
    provider: ProviderKind,
    clock: Clock,
}

impl<A> MeteredAudit<A> {
    pub fn new(
        inner: A,
        meter: Arc<dyn SandboxMeter>,
        provider: ProviderKind,
        clock: Clock,
    ) -> Self {
        Self {
            inner,
            meter,
            provider,
            clock,
        }
    }
}

impl<A: SandboxAudit> SandboxAudit for MeteredAudit<A> {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        let measures = measures_of(&event, self.provider, (self.clock)());
        self.inner.record(event)?;
        for measure in measures {
            self.meter.measure(measure);
        }
        Ok(())
    }

    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError> {
        self.inner.upload_ended(event)
    }

    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError> {
        self.inner.egress(event)
    }

    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError> {
        self.inner.connection(event)
    }
}

pub struct MeteredProvider {
    inner: Arc<dyn SandboxProvider>,
    meter: Arc<dyn SandboxMeter>,
    clock: Clock,
}

impl MeteredProvider {
    pub fn new(
        inner: Arc<dyn SandboxProvider>,
        meter: Arc<dyn SandboxMeter>,
        clock: Clock,
    ) -> Self {
        Self {
            inner,
            meter,
            clock,
        }
    }

    fn started(&self, since_ms: u64) {
        self.meter.measure(SandboxMeasure::WakePhase {
            provider: self.inner.capabilities().kind,
            phase: WakePhase::ProviderStart,
            millis: (self.clock)().saturating_sub(since_ms),
        });
    }
}

#[async_trait]
impl SandboxProvider for MeteredProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        self.inner.capabilities()
    }

    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError> {
        let since = (self.clock)();
        let created = self.inner.create(key, spec).await;
        if created.is_ok() {
            self.started(since);
        }
        created
    }

    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError> {
        let since = (self.clock)();
        let created = self.inner.restore(key, spec, from).await;
        if created.is_ok() {
            self.started(since);
        }
        created
    }

    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        self.inner.start(key).await
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        self.inner.stop(key).await
    }

    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
        self.inner.state(key).await
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let since = (self.clock)();
        let taken = self.inner.snapshot(key, request).await;
        if taken.is_ok() {
            self.meter.measure(SandboxMeasure::SnapshotTaken {
                provider: self.inner.capabilities().kind,
                millis: (self.clock)().saturating_sub(since),
            });
        }
        taken
    }

    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError> {
        self.inner.delete_snapshot(snapshot).await
    }

    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
        self.inner.destroy(key).await
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        self.inner.list(sandbox).await
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        self.inner.list_deployment(deployment).await
    }
}
