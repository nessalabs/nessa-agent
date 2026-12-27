use super::super::application::{
    Gateway, GatewayStartup as ApplicationStartup, GatewayStartupEvents, GatewayStartupPhase,
    StartupStep,
};
#[cfg(any(target_os = "macos", test))]
use super::super::application::{RuntimeCopyPhase, RuntimeCopyProgress};
#[cfg(any(target_os = "macos", test))]
use crate::host::{RuntimeCopy, RuntimeCopyState, RUNTIME_COPY};
use crate::{
    composition::HostDependencies,
    desktop_window::DESKTOP_WINDOW,
    gateway::domain::value_objects::BundledSurface,
    host::{self, GatewayStartup, GATEWAY_STARTUP},
    panel,
};
use std::sync::Arc;
#[cfg(any(target_os = "macos", test))]
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

pub(super) struct HostGatewayStartupEvents {
    app: AppHandle,
    launch_timings: std::sync::Arc<dyn crate::host_log::LaunchTimingStore>,
    #[cfg(any(target_os = "macos", test))]
    copy: RetainedRuntimeCopy,
}

#[cfg(any(target_os = "macos", test))]
struct RetainedRuntimeCopy {
    latest: Mutex<Option<RuntimeCopyProgress>>,
}

#[cfg(any(target_os = "macos", test))]
impl Default for RetainedRuntimeCopy {
    fn default() -> Self {
        Self {
            latest: Mutex::new(None),
        }
    }
}

#[cfg(any(target_os = "macos", test))]
impl RetainedRuntimeCopy {
    fn remember(&self, progress: &RuntimeCopyProgress) -> RuntimeCopy {
        *self
            .latest
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(*progress);
        runtime_copy_payload(progress)
    }

    fn latest(&self) -> Option<RuntimeCopyProgress> {
        *self
            .latest
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(any(target_os = "macos", test))]
fn runtime_copy_payload(progress: &RuntimeCopyProgress) -> RuntimeCopy {
    RuntimeCopy {
        state: match progress.state {
            RuntimeCopyPhase::Copying => RuntimeCopyState::Copying,
            RuntimeCopyPhase::Settled => RuntimeCopyState::Settled,
        },
        files_completed: progress.files_completed,
        files_total: progress.files_total,
        bytes_completed: progress.bytes_completed,
        bytes_total: progress.bytes_total,
    }
}

impl GatewayStartupEvents for HostGatewayStartupEvents {
    #[cfg(any(target_os = "macos", test))]
    fn runtime_copy(&self, progress: &RuntimeCopyProgress) {
        let payload = self.copy.remember(progress);
        for (label, _) in BUNDLED_WINDOWS {
            if let Err(error) = self.app.emit_to(label, RUNTIME_COPY, &payload) {
                tracing::warn!(
                    target: "nessa.launch",
                    label,
                    %error,
                    "could not publish runtime copy progress"
                );
            }
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn latest_runtime_copy(&self) -> Option<RuntimeCopyProgress> {
        self.copy.latest()
    }

    fn publish(&self, startup: &ApplicationStartup) {
        log_startup_phase(startup, &self.launch_timings);
        crate::roles::publish_state(&self.app);
        let payload = payload(startup);
        for (label, _) in BUNDLED_WINDOWS {
            if let Err(error) = self.app.emit_to(label, GATEWAY_STARTUP, &payload) {
                tracing::warn!(
                    target: "nessa.launch",
                    label,
                    %error,
                    "could not publish gateway startup"
                );
            }
        }
    }
}

fn log_startup_phase(
    startup: &ApplicationStartup,
    launch_timings: &std::sync::Arc<dyn crate::host_log::LaunchTimingStore>,
) {
    let revision = startup.revision();
    match startup.phase() {
        GatewayStartupPhase::Starting(step) => {
            tracing::info!(
                target: "nessa.launch",
                revision,
                step = ?step,
                "gateway startup step"
            );
        }
        GatewayStartupPhase::Ready => crate::host_log::gateway_ready(Arc::clone(launch_timings)),
        GatewayStartupPhase::Failed(error) => {
            tracing::error!(
                target: "nessa.launch",
                revision,
                cause = %error,
                "gateway startup failed"
            );
        }
    }
}

pub fn startup_events(
    app: &AppHandle,
    launch_timings: Arc<dyn crate::host_log::LaunchTimingStore>,
) -> Arc<dyn GatewayStartupEvents> {
    Arc::new(HostGatewayStartupEvents {
        app: app.clone(),
        launch_timings,
        #[cfg(any(target_os = "macos", test))]
        copy: RetainedRuntimeCopy::default(),
    })
}

fn retained_runtime_copy(gateway: Option<&Gateway>) -> Option<serde_json::Value> {
    #[cfg(any(target_os = "macos", test))]
    {
        gateway.and_then(|gateway| {
            gateway.runtime_copy().map(|progress| {
                serde_json::to_value(runtime_copy_payload(&progress))
                    .expect("a runtime copy report is a plain value")
            })
        })
    }
    #[cfg(not(any(target_os = "macos", test)))]
    {
        let _ = gateway;
        None
    }
}

fn payload(startup: &ApplicationStartup) -> GatewayStartup {
    let revision = startup.revision();
    match startup.phase() {
        GatewayStartupPhase::Starting(step) => GatewayStartup::Starting {
            revision,
            step: match step {
                StartupStep::Preparing => host::StartupStep::Preparing,
                StartupStep::Replacing => host::StartupStep::Replacing,
                StartupStep::Launching => host::StartupStep::Launching,
            },
        },
        GatewayStartupPhase::Ready => GatewayStartup::Ready { revision },
        GatewayStartupPhase::Failed(error) => GatewayStartup::Failed {
            revision,
            message: error.to_string(),
        },
    }
}

const BUNDLED_WINDOWS: [(&str, BundledSurface); 2] = [
    (panel::MAIN_WINDOW, BundledSurface::Main),
    (panel::SETUP_WINDOW, BundledSurface::Setup),
];

pub(crate) fn bundled_window(label: &str) -> Result<BundledSurface, String> {
    BUNDLED_WINDOWS
        .iter()
        .find(|(bundled, _)| *bundled == label)
        .map(|(_, surface)| *surface)
        .ok_or_else(|| "Only a bundled Nessa surface can access the gateway".into())
}

pub(crate) fn desktop_startup_wait() -> Duration {
    let timing: serde_json::Value =
        serde_json::from_str(include_str!("../../../../src/host/startup-timing.json"))
            .expect("startup timing is JSON");
    Duration::from_millis(
        timing["desktopStartupWaitMs"]
            .as_u64()
            .expect("desktopStartupWaitMs is a whole number of milliseconds"),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GatewayReader {
    Surface(BundledSurface),
    DesktopWindow,
}

impl GatewayReader {
    pub(crate) fn of_window(label: &str) -> Result<Self, String> {
        if label == DESKTOP_WINDOW {
            return Ok(Self::DesktopWindow);
        }
        bundled_window(label)
            .map(Self::Surface)
            .map_err(|_| "Only Nessa's own windows can read the gateway".into())
    }

    pub(crate) async fn ready(
        self,
        gateway: &Gateway,
        startup_wait: Duration,
    ) -> Result<(), GatewayUnread> {
        match self {
            Self::Surface(surface) => gateway
                .wait_ready(surface)
                .await
                .map_err(|error| GatewayUnread::Other(error.to_string())),
            Self::DesktopWindow => match gateway
                .settled_startup(startup_wait)
                .await
                .map_err(|error| GatewayUnread::Other(error.to_string()))?
                .phase()
            {
                GatewayStartupPhase::Ready => Ok(()),
                GatewayStartupPhase::Starting(_) => Err(GatewayUnread::StillStarting),
                GatewayStartupPhase::Failed(_) => Err(GatewayUnread::NotReady),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GatewayUnread {
    NotReady,
    StillStarting,
    Other(String),
}

#[tauri::command]
pub fn gateway_startup(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
) -> Result<GatewayStartup, String> {
    bundled_window(window.label())?;
    if let Some(mirrored) = crate::roles::mirrored_gateway(tauri::Manager::app_handle(&window)) {
        return Ok(mirrored);
    }
    deps.gateway
        .as_deref()
        .map(|gateway| gateway.startup().map(|startup| payload(&startup)))
        .transpose()
        .map(|startup| startup.unwrap_or(GatewayStartup::Unmanaged { revision: 0 }))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn runtime_copy(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
) -> Result<Option<serde_json::Value>, String> {
    bundled_window(window.label())?;
    Ok(retained_runtime_copy(deps.gateway.as_deref()))
}

#[tauri::command]
pub async fn retry_gateway_startup(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
) -> Result<(), String> {
    let surface = bundled_window(window.label())?;
    tracing::info!(
        target: "nessa.retry",
        command = "retry_gateway_startup",
        surface = ?surface,
        "attempt"
    );
    if let Some(forwarded) = crate::roles::retry_through_nessa(tauri::Manager::app_handle(&window))
    {
        return forwarded;
    }
    let Some(gateway) = deps.gateway.as_deref() else {
        tracing::info!(
            target: "nessa.retry",
            command = "retry_gateway_startup",
            surface = ?surface,
            outcome = "unmanaged",
            "outcome"
        );
        return Ok(());
    };
    match gateway.retry(surface).await {
        Ok(()) => {
            tracing::info!(
                target: "nessa.retry",
                command = "retry_gateway_startup",
                surface = ?surface,
                outcome = "succeeded",
                "outcome"
            );
            Ok(())
        }
        Err(error) => {
            let cause = error.to_string();
            tracing::warn!(
                target: "nessa.retry",
                command = "retry_gateway_startup",
                surface = ?surface,
                outcome = "failed",
                cause = %cause,
                "outcome"
            );
            Err(cause)
        }
    }
}

pub(crate) fn current_startup(gateway: Option<&Gateway>) -> GatewayStartup {
    gateway
        .and_then(|gateway| gateway.startup().ok())
        .map(|startup| payload(&startup))
        .unwrap_or(GatewayStartup::Unmanaged { revision: 0 })
}

pub(crate) async fn retry_for_panel(gateway: Option<std::sync::Arc<Gateway>>) {
    let Some(gateway) = gateway else {
        return;
    };
    match gateway.retry(BundledSurface::Main).await {
        Ok(()) => tracing::info!(
            target: "nessa.retry",
            command = "retry_gateway_startup",
            surface = "panel",
            outcome = "succeeded",
            "outcome"
        ),
        Err(error) => tracing::warn!(
            target: "nessa.retry",
            command = "retry_gateway_startup",
            surface = "panel",
            outcome = "failed",
            cause = %error,
            "outcome"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{bundled_window, payload, GatewayReader};
    use crate::{
        desktop_window::DESKTOP_WINDOW,
        gateway::{application::GatewayStartup, domain::value_objects::BundledSurface},
        host, panel,
    };

    #[test]
    fn the_desktop_window_reads_the_gateway_and_is_no_bundled_surface() {
        assert_eq!(
            GatewayReader::of_window(DESKTOP_WINDOW),
            Ok(GatewayReader::DesktopWindow)
        );
        assert!(bundled_window(DESKTOP_WINDOW).is_err());
        assert_eq!(
            GatewayReader::of_window(panel::MAIN_WINDOW),
            Ok(GatewayReader::Surface(BundledSurface::Main))
        );
        assert_eq!(
            GatewayReader::of_window(panel::SETUP_WINDOW),
            Ok(GatewayReader::Surface(BundledSurface::Setup))
        );
        assert!(GatewayReader::of_window("untrusted").is_err());
    }

    #[test]
    fn only_bundled_surfaces_may_reach_gateway_startup() {
        assert_eq!(bundled_window(panel::MAIN_WINDOW), Ok(BundledSurface::Main));
        assert_eq!(
            bundled_window(panel::SETUP_WINDOW),
            Ok(BundledSurface::Setup)
        );
        assert!(bundled_window("untrusted").is_err());
    }

    #[test]
    fn initial_managed_startup_keeps_its_revision_at_the_seam() {
        assert_eq!(
            payload(&GatewayStartup::starting()),
            host::GatewayStartup::Starting {
                revision: 0,
                step: host::StartupStep::Preparing,
            }
        );
    }
}

#[cfg(test)]
mod runtime_copy_snapshot {
    use super::{retained_runtime_copy, runtime_copy_payload, RetainedRuntimeCopy};
    use crate::gateway::application::testing::recording_gateway;
    use crate::gateway::application::{RuntimeCopyPhase, RuntimeCopyProgress};
    use crate::host::RuntimeCopyState;

    fn copying() -> RuntimeCopyProgress {
        RuntimeCopyProgress {
            state: RuntimeCopyPhase::Copying,
            files_completed: 1,
            files_total: 4,
            bytes_completed: 10,
            bytes_total: 40,
        }
    }

    #[test]
    fn a_later_report_replaces_what_a_late_subscriber_reads() {
        let retained = RetainedRuntimeCopy::default();
        assert_eq!(retained.latest(), None);

        let first = retained.remember(&copying());
        assert_eq!(retained.latest(), Some(copying()));
        assert_eq!(first, runtime_copy_payload(&copying()));
        assert_eq!(first.state, RuntimeCopyState::Copying);

        let settled = RuntimeCopyProgress::settled();
        let second = retained.remember(&settled);
        assert_eq!(retained.latest(), Some(settled));
        assert_eq!(second, runtime_copy_payload(&settled));
        assert_eq!(second.state, RuntimeCopyState::Settled);
        assert_eq!(second.files_completed, 0);
        let value = serde_json::to_value(second).unwrap();
        assert_eq!(value["state"], "settled");
        assert_eq!(value["filesCompleted"], 0);
        assert_eq!(value["bytesCompleted"], 0);
        assert_eq!(value["bytesTotal"], 0);
    }

    #[test]
    fn a_host_without_a_managed_gateway_has_no_runtime_copy_snapshot() {
        assert_eq!(retained_runtime_copy(None), None);
    }

    #[test]
    fn an_unreported_gateway_has_no_runtime_copy_snapshot() {
        let (gateway, _) = recording_gateway(Ok(
            crate::gateway::application::testing::reconciled_registration(),
        ));
        assert_eq!(retained_runtime_copy(Some(&gateway)), None);
        assert_eq!(gateway.runtime_copy(), None);
    }
}
