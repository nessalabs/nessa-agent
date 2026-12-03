use crate::core::RunError;
use crate::host_client::application::Receipt;
use crate::host_client::entrypoint::arguments::HostInvocation;
use std::io::Write;

#[cfg(unix)]
mod compose {
    use super::*;
    use crate::cli::application::Gateway;
    use crate::host_client::application::{
        host_status, install, list_hosts, open_host, remove_host, Bundles, Kind, Registry,
    };
    use crate::host_client::domain::Cause;
    use crate::host_client::entrypoint::arguments::BundleSource;
    use crate::host_client::entrypoint::arguments::HostAction;
    use crate::host_client::infrastructure::{
        ClockWaits, ConfigSshHosts, FileBundle, GatewayClaims, HostRunLock, LaptopRegistry,
        ProductReady, ReleaseBundle, SshHostLink, SystemBrowser, UnreachableRegistry,
    };
    use nessa_client_core::local_product::ProductCaller;
    use nessa_ssh_forward::domain::SshAlias;
    use nessa_ssh_forward::infrastructure::SshProgram;
    use std::cell::Cell;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    const MASTER_WAIT: Duration = Duration::from_secs(30);
    const LOCK_INTERVAL: Duration = Duration::from_secs(1);
    const LOCK_WAITS: u32 = 120;

    fn private_directory(path: &Path) -> Result<(), String> {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|error| format!("{} could not be made: {error}", path.display()))?;
        let metadata = std::fs::symlink_metadata(path)
            .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
        // SAFETY: getuid has no preconditions and cannot fail.
        let uid = unsafe { libc::getuid() };
        if !metadata.is_dir() || metadata.uid() != uid {
            return Err(format!(
                "{} is not a directory of this user",
                path.display()
            ));
        }
        if metadata.permissions().mode() & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(
                |error| format!("{} could not be made private: {error}", path.display()),
            )?;
        }
        Ok(())
    }

    struct Places {
        home: PathBuf,
        sockets: PathBuf,
        cache: PathBuf,
    }

    fn places() -> Result<Places, String> {
        let home = crate::env::home_folder_from_system().ok_or("HOME is not set")?;
        let sockets = home.join(".nessa/s");
        private_directory(&home.join(".nessa"))?;
        private_directory(&sockets)?;
        Ok(Places {
            cache: home.join(".nessa/host-bundles"),
            home,
            sockets,
        })
    }

    fn program() -> SshProgram {
        SshProgram {
            program: std::env::var_os("NESSA_SSH_PROGRAM").unwrap_or_else(|| "ssh".into()),
            path: None,
        }
    }

    fn browser(places: &Places) -> SystemBrowser {
        let default = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        SystemBrowser {
            program: std::env::var_os("NESSA_BROWSER_PROGRAM").unwrap_or_else(|| default.into()),
            directory: places.sockets.clone(),
        }
    }

    fn operation(action: &HostAction) -> &'static str {
        match action {
            HostAction::List => "list",
            HostAction::Add { .. } => "add",
            HostAction::Update { .. } => "update",
            HostAction::Status { .. } => "status",
            HostAction::Remove { .. } => "remove",
            HostAction::Open { .. } => "open",
        }
    }

    fn alias_of(action: &HostAction) -> Option<&SshAlias> {
        match action {
            HostAction::List => None,
            HostAction::Add { alias, .. }
            | HostAction::Update { alias, .. }
            | HostAction::Status { alias }
            | HostAction::Remove { alias, .. }
            | HostAction::Open { alias } => Some(alias),
        }
    }

    fn bundles(source: &BundleSource, places: &Places, work: &Path) -> Box<dyn Bundles> {
        match source {
            BundleSource::File(path) => Box::new(FileBundle {
                archive: std::path::absolute(path).unwrap_or_else(|_| path.clone()),
                work: work.to_path_buf(),
            }),
            BundleSource::Own => Box::new(ReleaseBundle::new(
                None,
                places.cache.clone(),
                work.to_path_buf(),
            )),
            BundleSource::Version(version) => Box::new(ReleaseBundle::new(
                Some(version.clone()),
                places.cache.clone(),
                work.to_path_buf(),
            )),
        }
    }

    pub(super) fn receipt(invocation: &HostInvocation, announce: &dyn Fn(&str)) -> Receipt {
        let name = operation(&invocation.action);
        let host = alias_of(&invocation.action)
            .map_or("", SshAlias::as_str)
            .to_owned();
        let places = match places() {
            Ok(places) => places,
            Err(detail) => return Receipt::refused(name, &host, Cause::Protocol, detail),
        };
        let program = program();
        let mut gateway =
            super::super::cli::connect(invocation.credential_file.clone(), ProductCaller::CLI);
        let mut unreachable = UnreachableRegistry(
            gateway
                .as_ref()
                .err()
                .map(ToString::to_string)
                .unwrap_or_default(),
        );
        let mut laptop;
        let registry: &mut dyn Registry = match gateway.as_mut() {
            Ok(gateway) => {
                laptop = LaptopRegistry {
                    gateway: gateway as &mut dyn Gateway,
                };
                &mut laptop
            }
            Err(_) => &mut unreachable,
        };
        let link =
            |alias: &SshAlias| SshHostLink::open(&program, alias, &places.sockets, MASTER_WAIT);
        let refused = |failure: crate::host_client::application::LinkFailure| {
            Receipt::refused(name, &host, failure.cause(), failure.detail().to_owned())
        };
        let _run = match &invocation.action {
            HostAction::Add { alias, .. }
            | HostAction::Update { alias, .. }
            | HostAction::Remove { alias, .. } => {
                match HostRunLock::acquire(&places.sockets, alias.as_str()) {
                    Ok(held) => Some(held),
                    Err(detail) => return Receipt::refused(name, &host, Cause::Locked, detail),
                }
            }
            _ => None,
        };
        match &invocation.action {
            HostAction::List => list_hosts(
                &ConfigSshHosts {
                    home: places.home.clone(),
                    program: program.clone(),
                },
                registry,
            ),
            HostAction::Add { alias, bundle } | HostAction::Update { alias, bundle } => {
                let work = match tempfile::Builder::new()
                    .prefix("host-")
                    .tempdir_in(&places.sockets)
                {
                    Ok(work) => work,
                    Err(error) => {
                        return Receipt::refused(name, &host, Cause::Protocol, error.to_string())
                    }
                };
                let bundles = bundles(bundle, &places, &work.path().join("bundle"));
                let mut link = match link(alias) {
                    Ok(link) => link,
                    Err(failure) => return refused(failure),
                };
                let kind = if name == "add" {
                    Kind::Add
                } else {
                    Kind::Update
                };
                let waits = ClockWaits {
                    interval: LOCK_INTERVAL,
                    left: Cell::new(LOCK_WAITS),
                };
                let receipt = install(
                    kind,
                    alias.as_str(),
                    matches!(bundle, BundleSource::Version(_)),
                    &mut link,
                    bundles.as_ref(),
                    &ProductReady,
                    registry,
                    &waits,
                    &GatewayClaims {
                        directory: places.sockets.clone(),
                    },
                );
                link.close();
                receipt
            }
            HostAction::Status { alias } => match link(alias) {
                Ok(mut link) => {
                    let receipt = host_status(alias.as_str(), &mut link, registry);
                    link.close();
                    receipt
                }
                Err(failure) => refused(failure),
            },
            HostAction::Remove { alias, uninstall } => match uninstall {
                None => remove_host(alias.as_str(), None, registry),
                Some(purge) => match link(alias) {
                    Ok(mut link) => {
                        let receipt =
                            remove_host(alias.as_str(), Some((*purge, &mut link)), registry);
                        link.close();
                        receipt
                    }
                    Err(failure) => refused(failure),
                },
            },
            HostAction::Open { alias } => {
                let mut link = match link(alias) {
                    Ok(link) => link,
                    Err(failure) => return refused(failure),
                };
                let browser = browser(&places);
                let (session, page) = match open_host(alias.as_str(), &mut link, &browser, registry)
                {
                    Ok(opened) => opened,
                    Err(receipt) => {
                        browser.forget();
                        link.close();
                        return receipt;
                    }
                };
                announce(&format!(
                    "Nessa on {} is open at {page} in your browser. Press Ctrl-C to close it.",
                    alias.as_str()
                ));
                wait_for_stop();
                browser.forget();
                let receipt = session.end(&mut link);
                link.close();
                receipt
            }
        }
    }

    fn wait_for_stop() {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        handle.block_on(async {
            let mut terminate =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = async {
                    match terminate.as_mut() {
                        Some(signal) => { signal.recv().await; }
                        None => std::future::pending::<()>().await,
                    }
                } => {}
            }
        });
    }
}

#[cfg(not(unix))]
mod compose {
    use super::*;
    use crate::host_client::domain::Cause;

    pub(super) fn receipt(invocation: &HostInvocation, _: &dyn Fn(&str)) -> Receipt {
        let _ = &invocation.action;
        Receipt::refused(
            "host",
            "",
            Cause::UnsupportedPlatform,
            "nessa host runs on macOS and Linux".into(),
        )
    }
}

pub(super) fn execute(invocation: HostInvocation) -> Result<(), RunError> {
    let announce = |text: &str| {
        let _ = writeln!(std::io::stderr(), "{text}");
    };
    let receipt = compose::receipt(&invocation, &announce);
    let mut out = std::io::stdout().lock();
    let printed = if invocation.json {
        writeln!(out, "{}", receipt.body())
    } else {
        writeln!(out, "{}", receipt.sentence())
    };
    printed
        .and_then(|()| out.flush())
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    match receipt.refusal() {
        None => Ok(()),
        Some(code) => Err(RunError::HostRefused(code.to_owned())),
    }
}
