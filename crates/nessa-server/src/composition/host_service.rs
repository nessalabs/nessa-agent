use crate::core::RunError;
use crate::host_install::domain::Refusal;
use crate::host_install::entrypoint::arguments::ServiceInvocation;
use crate::host_install::entrypoint::receipt::Receipt;
#[cfg(target_os = "linux")]
use crate::host_install::{
    application::{HostService, Initiator},
    entrypoint::arguments::ServiceAction,
    infrastructure::{FileHostDisk, HostPaths, LocalRunningGateway, SleepPause, SystemdUserUnit},
};
#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
const HEALTH_ATTEMPTS: u32 = 90;
#[cfg(target_os = "linux")]
const HEALTH_INTERVAL: Duration = Duration::from_secs(1);

pub(super) fn execute(invocation: ServiceInvocation) -> Result<(), RunError> {
    if invocation.action.mutates() {
        ignore_hangup();
    }
    let receipt = receipt_for(&invocation);
    receipt.print(&invocation.nonce)?;
    match receipt.failure() {
        None => Ok(()),
        Some(code) => Err(RunError::ServiceRefused(code.to_owned())),
    }
}

#[cfg(not(target_os = "linux"))]
fn receipt_for(_: &ServiceInvocation) -> Receipt {
    Receipt::refused(
        Refusal::UnsupportedPlatform,
        "nessa service runs on Linux hosts",
    )
}

#[cfg(target_os = "linux")]
fn host_paths(home: &std::path::Path) -> HostPaths {
    let mut paths = HostPaths::for_home(home);
    if !paths.machine_id.exists() {
        paths.machine_id = std::path::PathBuf::from("/var/lib/dbus/machine-id");
    }
    paths
}

#[cfg(target_os = "linux")]
fn receipt_for(invocation: &ServiceInvocation) -> Receipt {
    let Some(home) = crate::env::home_folder_from_system() else {
        return Receipt::refused(Refusal::IoFailed, "HOME is not set");
    };
    let paths = host_paths(&home);
    let disk = FileHostDisk::new(paths.clone());
    let program = |variable: &str, default: &str| {
        std::env::var_os(variable).unwrap_or_else(|| default.into())
    };
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let user = std::env::var("USER").unwrap_or_else(|_| uid.to_string());
    let initiator = Initiator {
        user: user.clone(),
        uid,
        from: std::env::var("SSH_CONNECTION")
            .ok()
            .and_then(|connection| connection.split_whitespace().next().map(str::to_owned)),
    };
    let unit = SystemdUserUnit::new(
        program("NESSA_SYSTEMCTL_PROGRAM", "systemctl"),
        program("NESSA_LOGINCTL_PROGRAM", "loginctl"),
        &home,
        user,
    );
    let gateway = LocalRunningGateway::new(paths.data.clone(), paths.root.join("versions"));
    let pause = SleepPause {
        attempts: HEALTH_ATTEMPTS,
        interval: HEALTH_INTERVAL,
    };
    let service = HostService {
        disk: &disk,
        unit: &unit,
        gateway: &gateway,
        pause: &pause,
        audit: &disk,
        nonce: invocation.nonce.as_str(),
        initiator: &initiator,
    };
    let outcome = match &invocation.action {
        ServiceAction::Stage {
            archive,
            sha256,
            version,
        } => service.stage(archive, sha256, version),
        ServiceAction::Activate { version } => service.activate(version),
        ServiceAction::Status => service.status(),
        ServiceAction::Repair => service.repair(),
        ServiceAction::Drain => service.drain(),
        ServiceAction::Reopen => service.reopen(),
        ServiceAction::Credential { gateway, client } => service.credential(gateway, client),
        ServiceAction::Identity => service.identity(),
        ServiceAction::LoginCode => service.login_code(),
        ServiceAction::Revoke { credential } => service.revoke(credential),
        ServiceAction::Prune => service.prune(),
        ServiceAction::Uninstall { purge, gateway } => {
            service.uninstall(*purge, gateway.as_deref())
        }
    };
    match outcome {
        Ok(fields) => Receipt::ok(fields),
        Err((refusal, detail)) => Receipt::refused(refusal, detail),
    }
}

#[cfg(unix)]
fn ignore_hangup() {
    // SAFETY: SIG_IGN installs no handler code; both signals are valid.
    unsafe {
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

#[cfg(not(unix))]
fn ignore_hangup() {}
