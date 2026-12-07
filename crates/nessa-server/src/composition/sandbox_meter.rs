//! Sandbox wake and cost measures as telemetry events and one log line each.
use nessa_sandbox::application::{SandboxMeasure, SandboxMeter};
use nessa_telemetry::{Event, MeasureKind, Telemetry};

pub(super) const WAKES: &str = "nessa.sandbox.wakes";
pub(super) const WAKE_DURATION: &str = "nessa.sandbox.wake.duration";
pub(super) const LOST_WAKES: &str = "nessa.sandbox.lost_wakes";
pub(super) const AWAKE_SECONDS: &str = "nessa.sandbox.awake.seconds";
pub(super) const SNAPSHOT_BYTES: &str = "nessa.sandbox.snapshot.bytes";
pub(super) const SNAPSHOT_DURATION: &str = "nessa.sandbox.snapshot.duration";
pub(super) const ORPHANS_SWEPT: &str = "nessa.sandbox.orphans.swept";
pub(super) const HELLOS_REFUSED: &str = "nessa.sandbox.hellos.refused";

pub(super) struct SandboxTelemetry {
    telemetry: Telemetry,
}

impl SandboxTelemetry {
    pub(super) fn new(telemetry: Telemetry) -> Self {
        Self { telemetry }
    }
}

struct Reading {
    name: &'static str,
    provider: &'static str,
    phase: Option<&'static str>,
    value: f64,
    kind: MeasureKind,
}

fn seconds(millis: u64) -> f64 {
    std::time::Duration::from_millis(millis).as_secs_f64()
}

fn reading(measure: SandboxMeasure) -> Reading {
    let counted = |name, provider: nessa_sandbox::application::ProviderKind| Reading {
        name,
        provider: provider.label(),
        phase: None,
        value: 1.0,
        kind: MeasureKind::Counter,
    };
    match measure {
        SandboxMeasure::Wake { provider } => counted(WAKES, provider),
        SandboxMeasure::LostWake { provider } => counted(LOST_WAKES, provider),
        SandboxMeasure::OrphanSwept { provider } => counted(ORPHANS_SWEPT, provider),
        SandboxMeasure::HelloRefused { provider, reason } => Reading {
            phase: Some(nessa_sandbox::application::refusal_label(reason)),
            ..counted(HELLOS_REFUSED, provider)
        },
        SandboxMeasure::WakePhase {
            provider,
            phase,
            millis,
        } => Reading {
            name: WAKE_DURATION,
            provider: provider.label(),
            phase: Some(phase.label()),
            value: seconds(millis),
            kind: MeasureKind::Gauge,
        },
        SandboxMeasure::Awake { provider, millis } => Reading {
            name: AWAKE_SECONDS,
            provider: provider.label(),
            phase: None,
            value: seconds(millis),
            kind: MeasureKind::Counter,
        },
        SandboxMeasure::Snapshot { provider, bytes } => Reading {
            name: SNAPSHOT_BYTES,
            provider: provider.label(),
            phase: None,
            value: bytes as f64,
            kind: MeasureKind::Gauge,
        },
        SandboxMeasure::SnapshotTaken { provider, millis } => Reading {
            name: SNAPSHOT_DURATION,
            provider: provider.label(),
            phase: None,
            value: seconds(millis),
            kind: MeasureKind::Gauge,
        },
    }
}

impl SandboxMeter for SandboxTelemetry {
    fn measure(&self, measure: SandboxMeasure) {
        let read = reading(measure);
        tracing::info!(
            measure = read.name,
            provider = read.provider,
            phase = read.phase.unwrap_or(""),
            value = read.value,
            "sandbox measure"
        );
        self.telemetry.emit_with(|| {
            Event::measure(
                read.name,
                read.value,
                read.kind,
                nessa_timer::clock::wall_now(),
            )
            .attr("provider", read.provider)
            .attr_some("phase", read.phase)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_sandbox::application::{ProviderKind, WakePhase};

    #[test]
    fn every_measure_reads_under_its_contract_name() {
        let provider = ProviderKind::LocalProcess;
        let read = |measure| {
            let read = reading(measure);
            (read.name, read.phase, read.value, read.kind)
        };
        assert_eq!(
            read(SandboxMeasure::Wake { provider }),
            (WAKES, None, 1.0, MeasureKind::Counter)
        );
        assert_eq!(
            read(SandboxMeasure::LostWake { provider }),
            (LOST_WAKES, None, 1.0, MeasureKind::Counter)
        );
        assert_eq!(
            read(SandboxMeasure::OrphanSwept { provider }),
            (ORPHANS_SWEPT, None, 1.0, MeasureKind::Counter)
        );
        assert_eq!(
            read(SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::Hello,
                millis: 1500
            }),
            (WAKE_DURATION, Some("hello"), 1.5, MeasureKind::Gauge)
        );
        assert_eq!(
            read(SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::ProviderStart,
                millis: 250
            }),
            (
                WAKE_DURATION,
                Some("provider_start"),
                0.25,
                MeasureKind::Gauge
            )
        );
        assert_eq!(
            read(SandboxMeasure::Awake {
                provider,
                millis: 90_000
            }),
            (AWAKE_SECONDS, None, 90.0, MeasureKind::Counter)
        );
        assert_eq!(
            read(SandboxMeasure::Snapshot {
                provider,
                bytes: 4096
            }),
            (SNAPSHOT_BYTES, None, 4096.0, MeasureKind::Gauge)
        );
        assert_eq!(
            read(SandboxMeasure::SnapshotTaken {
                provider,
                millis: 2000
            }),
            (SNAPSHOT_DURATION, None, 2.0, MeasureKind::Gauge)
        );
        assert_eq!(
            read(SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::Restore,
                millis: 500
            }),
            (WAKE_DURATION, Some("restore"), 0.5, MeasureKind::Gauge)
        );
        assert_eq!(
            read(SandboxMeasure::HelloRefused {
                provider,
                reason: nessa_protocol::sandbox_runner::RefusedReason::NotLeading
            }),
            (
                HELLOS_REFUSED,
                Some("not_leading"),
                1.0,
                MeasureKind::Counter
            )
        );
        assert_eq!(
            reading(SandboxMeasure::Wake { provider }).provider,
            "local-process"
        );
    }
}
