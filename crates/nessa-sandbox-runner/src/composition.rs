use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use nessa_protocol::sandbox_runner::{
    fingerprint, read_bootstrap_claims_unverified, Secret, ROUTE,
};
use nessa_protocol::sandbox_runner_cli::{
    digest_line, read_egress_value, unhex32, AllowLine, ArchiveLine, Archived,
};
use tokio::{net::TcpListener, task::JoinSet};

use crate::{
    application::{
        ports::{Disk, Network},
        service::{Ports, Service},
    },
    cli::{ArchiveTarget, EXIT_BUSY, EXIT_RESTORE_FAILED, EXIT_TOO_LARGE},
    domain::{
        environment::{Places, EMPTY_HOOKS, GIT_SYSTEM_CONFIG, GIT_SYSTEM_CONFIG_TEXT},
        firewall::{Ruleset, MODEL_PORT, PROXY_PORT},
        paths::{RunnerPaths, GIT_CREDENTIAL_HELPER, TOKEN_HELPER},
        runner::{Adoption, BootFacts, Event, Runner, UidPool},
    },
    infrastructure::{
        archive::{live_tree_digest, unpack_archive, write_archive, ArchiveError, ArchiveFile},
        egress_proxy::{self, Attribution, ProxySetup},
        firewall,
        leader_socket::WebSocketLeader,
        marked::Dialer,
        model_forwarder::{self, ModelForwarder},
        processes::{Isolation, LocalProcesses, WORKSPACE_GROUP},
        snapshots::{LocalSnapshots, STAGING},
        sockets::{self, ask_control, ControlReply, Tickets},
        transfer,
    },
};

pub use nessa_protocol::sandbox_runner_cli::{
    BOOTSTRAP_TOKEN, EGRESS as RUNNER_EGRESS, RESTORED, RESTORE_SHA256, RESTORE_URL, RUNNER_URL,
};
pub const TURN_UIDS: (u32, u32) = (20000, 20999);
pub const RESOLVE_AGAIN: Duration = Duration::from_secs(300);
pub const DECIDED: Dialer = Dialer {
    mark: Some(crate::domain::firewall::DECIDED_MARK),
};

pub fn digest(paths: &RunnerPaths) -> i32 {
    match live_tree_digest(paths) {
        Ok(tree) => {
            println!("{}", digest_line(&tree));
            0
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner digest: {error}");
            1
        }
    }
}

async fn deliver(
    file: &Path,
    target: &ArchiveTarget,
    allow_file: bool,
) -> Result<(), transfer::TransferError> {
    let delivered = match target {
        ArchiveTarget::Upload(url) => transfer::upload(file, url, allow_file).await,
        ArchiveTarget::File(destination) => tokio::fs::rename(file, destination)
            .await
            .or_else(|_| std::fs::copy(file, destination).map(|_| ()))
            .map_err(transfer::TransferError::Io),
    };
    let _ = std::fs::remove_file(file);
    delivered
}

fn archive_here(paths: &RunnerPaths, max_bytes: u64) -> Result<ArchiveFile, ArchiveError> {
    let staging = paths.at(STAGING);
    std::fs::create_dir_all(&staging)?;
    let destination = staging.join(format!("cli-{}.tar.zst", std::process::id()));
    let written = write_archive(paths, &destination, max_bytes);
    if written.is_err() {
        let _ = std::fs::remove_file(&destination);
    }
    written
}

pub async fn archive(paths: &RunnerPaths, max_bytes: u64, target: &ArchiveTarget) -> i32 {
    let (file, archived) = match ask_control(&paths.control_socket(), max_bytes).await {
        Ok(ControlReply::Busy) => {
            println!("{}", ArchiveLine::Busy.line());
            return EXIT_BUSY;
        }
        Ok(ControlReply::TooLarge { max_bytes }) => {
            println!("{}", ArchiveLine::TooLarge { max_bytes }.line());
            return EXIT_TOO_LARGE;
        }
        Ok(ControlReply::Failed(message)) => {
            eprintln!("nessa-sandbox-runner archive: {message}");
            return 1;
        }
        Ok(ControlReply::Archived {
            path,
            bytes,
            sha256,
            tree,
        }) => match (unhex32(&sha256), unhex32(&tree)) {
            (Some(sha256), Some(tree)) => (
                path,
                Archived {
                    bytes,
                    sha256,
                    tree,
                },
            ),
            _ => {
                eprintln!("nessa-sandbox-runner archive: the runner's answer is unreadable");
                return 1;
            }
        },
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            match archive_here(paths, max_bytes) {
                Ok(file) => (
                    file.path,
                    Archived {
                        bytes: file.bytes,
                        sha256: file.sha256,
                        tree: file.tree,
                    },
                ),
                Err(ArchiveError::TooLarge { max_bytes }) => {
                    println!("{}", ArchiveLine::TooLarge { max_bytes }.line());
                    return EXIT_TOO_LARGE;
                }
                Err(error) => {
                    eprintln!("nessa-sandbox-runner archive: {error}");
                    return 1;
                }
            }
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner archive: {error}");
            return 1;
        }
    };
    match deliver(&file, target, !paths.is_system()).await {
        Ok(()) => {
            println!("{}", ArchiveLine::Archived(archived).line());
            0
        }
        Err(error) => {
            eprintln!("nessa-sandbox-runner archive: {error}");
            1
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BootEnvironment {
    pub runner_url: String,
    pub bootstrap: Secret,
    pub egress: Option<Vec<AllowLine>>,
    pub restore: Option<(String, [u8; 32])>,
}

pub fn read_boot_environment(
    read: impl Fn(&str) -> Option<String>,
) -> Result<BootEnvironment, String> {
    let runner_url = read(RUNNER_URL).ok_or(format!("{RUNNER_URL} is not set"))?;
    let runner_url = match runner_url.split_once("://") {
        Some((scheme, rest)) if matches!(scheme, "ws" | "wss") && !rest.contains('/') => {
            format!("{runner_url}{ROUTE}")
        }
        Some(("ws" | "wss", _)) => runner_url,
        _ => return Err(format!("{RUNNER_URL} is not a ws or wss URL")),
    };
    let bootstrap = Secret(read(BOOTSTRAP_TOKEN).ok_or(format!("{BOOTSTRAP_TOKEN} is not set"))?);
    let egress = read(RUNNER_EGRESS)
        .map(|value| read_egress_value(&value).map_err(|error| format!("{RUNNER_EGRESS}: {error}")))
        .transpose()?;
    let restore = match (read(RESTORE_URL), read(RESTORE_SHA256)) {
        (None, None) => None,
        (Some(url), Some(sha)) => {
            let mut digest = [0u8; 32];
            hex::decode_to_slice(&sha, &mut digest)
                .map_err(|_| format!("{RESTORE_SHA256} is not a sha256"))?;
            Some((url, digest))
        }
        _ => return Err(format!("{RESTORE_URL} and {RESTORE_SHA256} go together")),
    };
    Ok(BootEnvironment {
        runner_url,
        bootstrap,
        egress,
        restore,
    })
}

async fn restore(paths: &RunnerPaths, url: &str, sha256: &[u8; 32]) -> Result<(), String> {
    let marker = paths.at(RESTORED);
    let expected = hex::encode(sha256);
    if std::fs::read_to_string(&marker).is_ok_and(|held| held.trim() == expected) {
        return Ok(());
    }
    let staging = paths.at(STAGING);
    std::fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    let file = staging.join("restore.tar.zst");
    transfer::fetch(url, &file, !paths.is_system(), transfer::MAX_FETCH_BYTES)
        .await
        .map_err(|error| error.to_string())?;
    let unpack_paths = paths.clone();
    let sha256 = *sha256;
    let unpacked = tokio::task::spawn_blocking(move || {
        let unpacked = unpack_archive(&unpack_paths, &file, &sha256);
        let _ = std::fs::remove_file(&file);
        unpacked
    })
    .await
    .map_err(|error| error.to_string())?;
    unpacked.map_err(|error| error.to_string())?;
    let written = marker.with_extension("new");
    if let Some(parent) = marker.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("restore marker: {error}"))?;
    }
    std::fs::write(&written, &expected)
        .and_then(|()| std::fs::rename(&written, &marker))
        .map_err(|error| format!("restore marker: {error}"))
}

fn instance_nonce() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(hex::encode(bytes))
}

struct WorkspaceDisk {
    path: PathBuf,
}

impl Disk for WorkspaceDisk {
    fn used_bytes(&self) -> u64 {
        let Ok(path) = std::ffi::CString::new(self.path.as_os_str().as_encoded_bytes()) else {
            return 0;
        };
        let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
            return 0;
        }
        (stat.f_blocks.saturating_sub(stat.f_bfree) as u64).saturating_mul(stat.f_frsize as u64)
    }
}

struct ForwarderNetwork {
    forwarder: Arc<ModelForwarder>,
}

impl Network for ForwarderNetwork {
    fn configure(&self, adoption: Adoption) {
        if let Err(error) = self.forwarder.configure(&adoption) {
            eprintln!("nessa-sandbox-runner: model forwarder: {error}");
        }
    }

    fn egress_policy(&self, _policy: nessa_protocol::sandbox_runner::EgressPolicy) {}
}

fn helper_path(paths: &RunnerPaths, fixed: &str) -> String {
    if paths.is_system() {
        return fixed.to_owned();
    }
    let name = Path::new(fixed).file_name().unwrap_or_default();
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| PathBuf::from(fixed))
        .display()
        .to_string()
}

async fn listen(system: bool, port: u16) -> std::io::Result<(TcpListener, SocketAddr)> {
    let listener = TcpListener::bind(("127.0.0.1", if system { port } else { 0 })).await?;
    let address = listener.local_addr()?;
    Ok((listener, address))
}

async fn guard(
    ruleset_base: Ruleset,
    rules: Option<Vec<AllowLine>>,
    tasks: &mut JoinSet<()>,
) -> Result<(), String> {
    let mut ruleset = ruleset_base;
    if let Some(rules) = &rules {
        ruleset.runner_targets = Some(firewall::resolve(rules).await);
    }
    firewall::apply(&ruleset, false)
        .await
        .map_err(|error| error.to_string())?;
    if let Some(rules) = rules {
        tasks.spawn(async move {
            loop {
                nessa_timer::clock::sleep(RESOLVE_AGAIN).await;
                let targets = firewall::resolve(&rules).await;
                if ruleset.runner_targets.as_ref() != Some(&targets) && !targets.is_empty() {
                    ruleset.runner_targets = Some(targets);
                    if let Err(error) = firewall::apply(&ruleset, false).await {
                        eprintln!("nessa-sandbox-runner: firewall: {error}");
                    }
                }
            }
        });
    }
    Ok(())
}

fn prepare_system(paths: &RunnerPaths) -> std::io::Result<()> {
    use std::os::unix::fs::{chown, PermissionsExt};
    let workspace = paths.workspace();
    chown(&workspace, Some(0), Some(WORKSPACE_GROUP))?;
    std::fs::set_permissions(&workspace, std::fs::Permissions::from_mode(0o2775))?;
    std::fs::set_permissions(
        paths.at("/var/lib/nessa-runner"),
        std::fs::Permissions::from_mode(0o700),
    )?;
    std::fs::create_dir_all(paths.at(EMPTY_HOOKS))?;
    let git_config = paths.at(GIT_SYSTEM_CONFIG);
    if let Some(parent) = git_config.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&git_config, GIT_SYSTEM_CONFIG_TEXT)?;
    std::fs::set_permissions(&git_config, std::fs::Permissions::from_mode(0o644))?;
    Ok(())
}

pub async fn run(paths: RunnerPaths) -> i32 {
    match serve(paths, Isolation::detect(), |name| std::env::var(name).ok()).await {
        Ok(code) => code,
        Err((code, message)) => {
            eprintln!("nessa-sandbox-runner: {message}");
            code
        }
    }
}

pub async fn serve(
    paths: RunnerPaths,
    isolation: Isolation,
    read: impl Fn(&str) -> Option<String>,
) -> Result<i32, (i32, String)> {
    let failed = |message: String| (1, message);
    let began = nessa_timer::clock::now();
    let since = |moment: nessa_timer::clock::Instant| {
        u64::try_from(nessa_timer::clock::now().duration_since(moment).as_millis())
            .unwrap_or(u64::MAX)
    };
    let mut restore_ms = 0;
    let boot = read_boot_environment(read).map_err(failed)?;
    let claims = read_bootstrap_claims_unverified(&boot.bootstrap.0)
        .map_err(|error| failed(format!("{BOOTSTRAP_TOKEN}: {error:?}")))?;
    if let Some((url, sha256)) = &boot.restore {
        let restoring = nessa_timer::clock::now();
        restore(&paths, url, sha256)
            .await
            .map_err(|message| (EXIT_RESTORE_FAILED, format!("restore: {message}")))?;
        restore_ms = since(restoring);
    }
    for directory in [
        paths.workspace(),
        paths.native_store(),
        paths.run_directory(),
    ] {
        std::fs::create_dir_all(&directory)
            .map_err(|error| failed(format!("{}: {error}", directory.display())))?;
    }
    let system = matches!(isolation, Isolation::Users { .. });
    if system {
        prepare_system(&paths).map_err(|error| failed(format!("prepare: {error}")))?;
    }
    let own_uid = unsafe { libc::geteuid() };
    let pool = if system {
        UidPool::Isolated {
            first: TURN_UIDS.0,
            last: TURN_UIDS.1,
        }
    } else {
        UidPool::Shared(own_uid)
    };
    let mut tasks = JoinSet::new();
    if system {
        let base = Ruleset {
            turn_uids: TURN_UIDS,
            runner_uid: own_uid,
            runner_targets: None,
        };
        guard(base, boot.egress.clone(), &mut tasks)
            .await
            .map_err(|message| failed(format!("firewall: {message}")))?;
    }
    let (model_listener, model_address) = listen(system, MODEL_PORT)
        .await
        .map_err(|e| failed(e.to_string()))?;
    let (proxy_listener, proxy_address) = listen(system, PROXY_PORT)
        .await
        .map_err(|e| failed(e.to_string()))?;
    let places = Places {
        model_base_url: format!("http://{model_address}"),
        egress_proxy: format!("http://{proxy_address}"),
        token_helper: helper_path(&paths, TOKEN_HELPER),
        git_credential_helper: helper_path(&paths, GIT_CREDENTIAL_HELPER),
        workspace: paths.workspace().display().to_string(),
        runner_root: (!paths.is_system()).then(|| paths.at("/").display().to_string()),
        git_system_config: system.then(|| paths.at(GIT_SYSTEM_CONFIG).display().to_string()),
    };
    let dialer = if system { DECIDED } else { Dialer::default() };
    let tickets = Arc::new(Tickets::default());
    let channels = tickets.channels();
    let forwarder = Arc::new(ModelForwarder::new(dialer));
    let facts = BootFacts {
        sandbox: claims.sandbox,
        store_incarnation: claims.store_incarnation,
        generation: claims.generation,
        instance: instance_nonce().map_err(failed)?,
        bootstrap: boot.bootstrap,
        protocol: fingerprint(),
        build: env!("CARGO_PKG_VERSION").to_owned(),
        setup_ms: since(began),
        restore_ms,
    };
    let ports = Ports {
        leader: Arc::new(WebSocketLeader::new(boot.runner_url)),
        processes: Arc::new(LocalProcesses::new(
            paths.clone(),
            places,
            isolation,
            channels.clone(),
        )),
        answers: tickets.clone(),
        network: Arc::new(ForwarderNetwork {
            forwarder: forwarder.clone(),
        }),
        snapshots: Arc::new(LocalSnapshots::new(paths.clone(), tickets.clone())),
        disk: Arc::new(WorkspaceDisk {
            path: paths.workspace(),
        }),
    };
    let service = Service::new(Runner::new(facts, pool), ports);
    let inbox = service.inbox();
    let bind = |path: PathBuf, mode: u32| {
        sockets::bind(&path, mode).map_err(|error| failed(format!("{}: {error}", path.display())))
    };
    sockets::serve_token(
        bind(paths.token_socket(), 0o666)?,
        tickets.clone(),
        inbox.clone(),
        &mut tasks,
    );
    sockets::serve_git(
        bind(paths.git_credential_socket(), 0o666)?,
        tickets.clone(),
        inbox.clone(),
        &mut tasks,
    );
    sockets::serve_mcp(
        bind(paths.mcp_socket(), 0o666)?,
        tickets.clone(),
        channels,
        inbox.clone(),
        &mut tasks,
    );
    sockets::serve_control(
        bind(paths.control_socket(), 0o600)?,
        tickets.clone(),
        inbox.clone(),
        &mut tasks,
    );
    model_forwarder::serve(model_listener, forwarder, &mut tasks);
    egress_proxy::serve(
        proxy_listener,
        ProxySetup {
            attribution: if system {
                Attribution::ProcNet
            } else {
                Attribution::Fixed(own_uid)
            },
            dialer,
        },
        tickets,
        inbox.clone(),
        &mut tasks,
    );
    tasks.spawn(async move {
        if let Ok(mut terminate) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            terminate.recv().await;
            let _ = inbox.send(Event::Terminating);
        }
    });
    eprintln!("nessa-sandbox-runner: serving, model {model_address}, proxy {proxy_address}");
    Ok(service.run().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn boot_environment_rules() {
        let boot = read_boot_environment(env(&[
            (RUNNER_URL, "wss://a.example"),
            (BOOTSTRAP_TOKEN, "t"),
        ]))
        .unwrap();
        assert_eq!(boot.runner_url, "wss://a.example/v1/sandbox-runner");
        assert_eq!(boot.egress, None);
        let boot = read_boot_environment(env(&[
            (RUNNER_URL, "ws://127.0.0.1:9/v1/sandbox-runner"),
            (BOOTSTRAP_TOKEN, "t"),
            (RUNNER_EGRESS, r#"[{"host":"a.example","port":443}]"#),
        ]))
        .unwrap();
        assert_eq!(boot.runner_url, "ws://127.0.0.1:9/v1/sandbox-runner");
        assert_eq!(boot.egress.map(|rules| rules.len()), Some(1));
        assert!(
            read_boot_environment(env(&[(RUNNER_URL, "https://a"), (BOOTSTRAP_TOKEN, "t")]))
                .is_err()
        );
        assert!(read_boot_environment(env(&[(RUNNER_URL, "wss://a")])).is_err());
        assert!(read_boot_environment(env(&[
            (RUNNER_URL, "wss://a"),
            (BOOTSTRAP_TOKEN, "t"),
            (RESTORE_URL, "file:///x")
        ]))
        .is_err());
    }
}
