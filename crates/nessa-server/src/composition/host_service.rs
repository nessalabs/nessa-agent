use crate::core::RunError;
use crate::host_install::application::HostService;
use crate::host_install::domain::Refusal;
use crate::host_install::entrypoint::arguments::{ServiceAction, ServiceInvocation};
use crate::host_install::entrypoint::receipt::Receipt;
#[cfg(target_os = "linux")]
use crate::host_install::{
    application::HostDisk,
    infrastructure::{FileHostDisk, HostPaths, LocalRunningGateway, SleepPause, SystemdUserUnit},
};
use std::time::Duration;

const HEALTH_ATTEMPTS: u32 = 90;
const HEALTH_INTERVAL: Duration = Duration::from_secs(1);

pub(super) fn execute(invocation: ServiceInvocation) -> Result<(), RunError> {
    if invocation.action.mutates() {
        ignore_hangup();
    }
    let receipt = receipt_for(&invocation);
    #[cfg(target_os = "linux")]
    if invocation.action.mutates() {
        if let Some(home) = crate::env::home_folder_from_system() {
            let disk = FileHostDisk::new(host_paths(&home));
            if let Err(error) = disk.write_receipt(invocation.nonce.as_str(), &receipt.kept()) {
                tracing::warn!(error = %error.0, "nessa service receipt could not be kept");
            }
        }
    }
    receipt.print(&invocation.nonce)?;
    if receipt.is_ok() {
        Ok(())
    } else {
        Err(RunError::ServiceRefused(
            receipt.body()["refusal"]
                .as_str()
                .unwrap_or("io_failed")
                .to_owned(),
        ))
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
    let user = std::env::var("USER").unwrap_or_else(|_| {
        // SAFETY: getuid has no preconditions and cannot fail.
        unsafe { libc::getuid() }.to_string()
    });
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
        ServiceAction::Prune => service.prune(),
        ServiceAction::Uninstall { purge } => service.uninstall(*purge),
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
