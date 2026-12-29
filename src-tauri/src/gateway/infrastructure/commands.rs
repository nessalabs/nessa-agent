use super::super::application::{
    Gateway, GatewayStartup as ApplicationStartup, GatewayStartupEvents, GatewayStartupPhase,
    StartupStep,
};
use crate::{
    composition::GatewayDeps,
    desktop_window::DESKTOP_WINDOW,
    gateway::domain::value_objects::BundledSurface,
    host::{self, GatewayStartup, GATEWAY_STARTUP},
    panel,
};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

pub(super) struct HostGatewayStartupEvents {
    app: AppHandle,
    launch_timings: std::sync::Arc<dyn crate::host_log::LaunchTimingStore>,
}

impl GatewayStartupEvents for HostGatewayStartupEvents {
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
    })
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
    deps: State<'_, GatewayDeps>,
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
pub async fn retry_gateway_startup(
    window: WebviewWindow,
    deps: State<'_, GatewayDeps>,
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
