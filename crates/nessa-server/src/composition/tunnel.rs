use super::runtime_config::TunnelConfig;
use nessa_deployment::application::each_run;
use nessa_device_pairing::tunnel::application::{
    CloudflareTunnel, LaunchRefusal, TunnelFailure, TunnelMode, TunnelProvider, TunnelSetting,
    TunnelStatus, TunnelView,
};
use nessa_device_pairing::tunnel::infrastructure::cloudflare::{
    CloudflareService, MakeArchives, Program, ShepherdKept, READY_WITHIN,
};
use nessa_device_pairing::tunnel::infrastructure::files::TunnelFiles;
use nessa_https_archives::application::ArchiveSource;
use nessa_https_archives::infrastructure::HttpsArchives;
use shepherd::{
    KeptError, KeptName, KeptProcesses, ServiceFailureKind, ServiceOptions, ServiceStatus,
    ServiceStop, SupervisorBuilder, TerminateOptions,
};
use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, PoisonError},
};
use tokio::{sync::watch, task::JoinHandle};

const SERVICE_NAME: &str = "cloudflared";
const OWNER: &str = "nessa-gateway";
const UNKEPT_RECORD: &str = "process.json";

pub(super) struct PreparedTunnel {
    files: TunnelFiles,
    ingress: SocketAddr,
    setting: Option<TunnelSetting>,
    status: watch::Sender<TunnelStatus>,
    running: watch::Sender<Option<TunnelSetting>>,
}

impl PreparedTunnel {
    pub(super) fn view(&self) -> TunnelView {
        TunnelView {
            status: self.status.subscribe(),
        }
    }

    pub(super) fn setting(&self) -> Option<TunnelSetting> {
        self.setting.clone()
    }

    pub(super) fn running(&self) -> watch::Receiver<Option<TunnelSetting>> {
        self.running.subscribe()
    }

    pub(super) fn ingress(&self) -> SocketAddr {
        self.ingress
    }

    #[cfg(test)]
    pub(super) fn ingress_failed(self) -> JoinHandle<()> {
        self.running.send_replace(None);
        self.status
            .send_replace(TunnelStatus::Failed(TunnelFailure::Unavailable("ingress")));
        tokio::spawn(release(self.files))
    }

    pub(super) fn ingress_failed_on(
        self,
        scheduler: &dyn nessa_deployment::application::Scheduler,
    ) {
        self.running.send_replace(None);
        self.status
            .send_replace(TunnelStatus::Failed(TunnelFailure::Unavailable("ingress")));
        scheduler.keep("tunnel_release", each_run(self.files, release));
    }
}

fn service_name() -> KeptName {
    KeptName::new(SERVICE_NAME).expect("the service's name is a kept name")
}

fn kept(files: &TunnelFiles) -> Result<KeptProcesses, KeptError> {
    shepherd::kept_processes(files.kept_directory(), OWNER)
}

async fn release(files: TunnelFiles) {
    forget_unkept(&files);
    if !files.kept_directory().is_dir() {
        return;
    }
    let kept = match kept(&files) {
        Ok(kept) => kept,
        Err(KeptError::Unsupported) => return,
        Err(error) => {
            tracing::warn!(%error, "the tunnel's kept program could not be looked up");
            return;
        }
    };
    match kept.adopt(&service_name()).await {
        Ok(Some(process)) => {
            let ended = process.terminate(TerminateOptions::default()).await;
            if !ended.outcome.is_verified() {
                tracing::warn!(
                    outcome = ?ended.outcome,
                    "the tunnel's kept program could not be confirmed gone"
                );
            }
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "the tunnel's kept program could not be ended"),
    }
}

fn forget_unkept(files: &TunnelFiles) {
    let record = files.directory().join(UNKEPT_RECORD);
    if std::fs::remove_file(&record).is_ok() {
        tracing::warn!(
            "a tunnel program recorded before shepherd kept it is no longer followed; \
             end any cloudflared still running from an earlier version"
        );
    }
}

fn tunnel_status(
    status: &ServiceStatus<nessa_protocol::tunnel::TunnelAddress>,
    refused: Option<TunnelFailure>,
) -> Option<TunnelStatus> {
    match status {
        ServiceStatus::Starting { attempt } => (*attempt <= 1).then_some(TunnelStatus::Starting),
        ServiceStatus::Ready { value, .. } => Some(TunnelStatus::Ready(value.clone())),
        ServiceStatus::Backoff { kind, .. } | ServiceStatus::Failed { kind, .. } => {
            Some(TunnelStatus::Failed(match kind {
                ServiceFailureKind::Launch => refused.unwrap_or(TunnelFailure::Start),
                ServiceFailureKind::ReadyCheck | ServiceFailureKind::NotReadyInTime => {
                    TunnelFailure::NotReady
                }
                ServiceFailureKind::Start
                | ServiceFailureKind::ExitedBeforeReady
                | ServiceFailureKind::Exited => TunnelFailure::Start,
            }))
        }
        ServiceStatus::Stopping | ServiceStatus::Stopped | ServiceStatus::Released { .. } => None,
    }
}

pub(super) fn prepare(namespace: &Path, config: &TunnelConfig) -> PreparedTunnel {
    let files = TunnelFiles::new(namespace);
    let (status, _) = watch::channel(TunnelStatus::Starting);
    let tunnel = match (config.mode, &config.hostname) {
        (TunnelMode::Quick, _) => Some(CloudflareTunnel::Quick),
        (TunnelMode::Named, Some(address)) => match files.read_token() {
            Ok(Some(token)) => Some(CloudflareTunnel::Named {
                address: address.clone(),
                token,
            }),
            Ok(None) | Err(_) => None,
        },
        (TunnelMode::Named, None) => None,
    };
    if tunnel.is_none() {
        tracing::warn!("the named tunnel's token could not be read; the tunnel is not started");
        status.send_replace(TunnelStatus::Failed(TunnelFailure::Unavailable("token")));
    }
    let setting = tunnel.map(|tunnel| TunnelSetting {
        ingress: config.ingress,
        provider: TunnelProvider::Cloudflare(tunnel),
    });
    let (running, _) = watch::channel(setting.clone());
    PreparedTunnel {
        files,
        ingress: config.ingress,
        setting,
        status,
        running,
    }
}

pub(super) fn start(
    prepared: PreparedTunnel,
    mut stop: watch::Receiver<bool>,
) -> Option<JoinHandle<()>> {
    let PreparedTunnel {
        files,
        ingress,
        setting,
        status,
        running,
    } = prepared;
    let setting = setting?;
    forget_unkept(&files);
    let kept = match kept(&files) {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, "the tunnel's program cannot be kept; the tunnel is not started");
            let reason = match error {
                KeptError::Unsupported => "unsupported",
                _ => "storage",
            };
            status.send_replace(TunnelStatus::Failed(TunnelFailure::Unavailable(reason)));
            running.send_replace(None);
            return None;
        }
    };
    let archives: MakeArchives = Arc::new(|| {
        HttpsArchives::new()
            .ok()
            .map(|archives| Box::new(archives) as Box<dyn ArchiveSource>)
    });
    let TunnelProvider::Cloudflare(tunnel) = setting.provider;
    let refused = LaunchRefusal::default();
    let service = CloudflareService::new(
        files,
        Program::chosen(),
        archives,
        tunnel,
        ingress,
        Arc::new(ShepherdKept::new(kept.clone(), service_name())),
        refused.clone(),
    );
    Some(tokio::spawn(async move {
        let supervisor = shepherd::service_supervisor(&SupervisorBuilder::new().build());
        let options = ServiceOptions {
            ready_within: READY_WITHIN,
            kept: Some(kept),
            ..ServiceOptions::default()
        };
        let handle = supervisor
            .start(service_name(), service, options)
            .expect("one tunnel service per run");
        let mut watching = handle.status();
        loop {
            let latest = watching.borrow_and_update().clone();
            let refused = *refused.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(now) = tunnel_status(&latest, refused) {
                status.send_replace(now);
            }
            tokio::select! {
                changed = watching.changed() => if changed.is_err() {
                    return;
                },
                _ = stop.wait_for(|stopped| *stopped) => break,
            }
        }
        handle.stop(ServiceStop::Leave).await;
    }))
}

#[cfg(test)]
pub(super) fn release_kept(namespace: &Path) -> JoinHandle<()> {
    tokio::spawn(release(TunnelFiles::new(namespace)))
}

pub(super) fn release_kept_on(
    namespace: &Path,
    scheduler: &dyn nessa_deployment::application::Scheduler,
) {
    scheduler.keep(
        "tunnel_release_kept",
        each_run(TunnelFiles::new(namespace), release),
    );
}

#[cfg(test)]
#[path = "../../tests/composition/tunnel.rs"]
mod tests;
