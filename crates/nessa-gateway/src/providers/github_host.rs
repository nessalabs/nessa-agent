use super::mcp::{Client, MirrorAudit, MirrorOutcome, MirrorRun};
use nessa_auth::domain::Owner;
use nessa_issues::application::{
    github_scope, GithubMirrors, MirrorBinding, MirrorStore, MirrorsFuture, RunEnd, SyncOutcome,
    SyncReport, WallClock,
};
use nessa_sdk::application::agent_execution::providers::HarnessProcess;
use nessa_sdk::infrastructure::clock::Clock as McpClock;
use nessa_timer::clock::timeout;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub const PROVIDER_DATA: &str = "NESSA_PROVIDER_DATA";
const RUN_TIMEOUT: Duration = Duration::from_secs(120);
const CLEANUP_GRACE: Duration = Duration::from_millis(250);
const CLEANUP_KILL: Duration = Duration::from_secs(1);

pub trait ProviderProcesses: Send + Sync {
    fn start(&self, data: &Path) -> Option<HarnessProcess>;
}

pub struct ServeGithub {
    executable: PathBuf,
    environment: Vec<(String, String)>,
}

impl ServeGithub {
    pub fn new(executable: PathBuf, environment: Vec<(String, String)>) -> Option<Self> {
        executable.is_absolute().then_some(Self {
            executable,
            environment,
        })
    }
}

impl ProviderProcesses for ServeGithub {
    fn start(&self, data: &Path) -> Option<HarnessProcess> {
        let mut environment: Vec<(String, String)> = self
            .environment
            .iter()
            .filter(|(name, _)| name != PROVIDER_DATA)
            .cloned()
            .collect();
        environment.push((PROVIDER_DATA.to_owned(), data.to_str()?.to_owned()));
        crate::core::infrastructure::process::start(
            &self.executable,
            &[OsString::from("issue-provider"), OsString::from("github")],
            data,
            environment,
        )
        .ok()
    }
}

pub struct BuiltInGithub {
    processes: Arc<dyn ProviderProcesses>,
    data: PathBuf,
    mirrors: Arc<dyn MirrorStore>,
    clock: Arc<dyn McpClock>,
    wall: Arc<dyn WallClock>,
    turns: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
}

impl BuiltInGithub {
    pub fn new(
        processes: Arc<dyn ProviderProcesses>,
        data: PathBuf,
        mirrors: Arc<dyn MirrorStore>,
        clock: Arc<dyn McpClock>,
        wall: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            processes,
            data,
            mirrors,
            clock,
            wall,
            turns: Mutex::new(HashMap::new()),
        }
    }

    pub fn directory(&self, owner: &Owner) -> PathBuf {
        use sha2::{Digest, Sha256};
        let key = serde_json::json!([
            owner.organization().as_str(),
            owner.subject().kind(),
            owner.subject().id()
        ]);
        let digest = Sha256::digest(key.to_string().as_bytes());
        let name: String = digest[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.data.join(name)
    }

    fn turn(&self, directory: &Path) -> Arc<tokio::sync::Mutex<()>> {
        self.turns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(directory.to_path_buf())
            .or_default()
            .clone()
    }

    pub(crate) async fn open(&self, owner: &Owner) -> Option<Opened> {
        let directory = self.directory(owner);
        nessa_local_storage::create_directory(&directory).ok()?;
        let held = self.turn(&directory).lock_owned().await;
        let HarnessProcess {
            input,
            output,
            mut control,
        } = self.processes.start(&directory)?;
        match Client::open(input, output, self.clock.clone()).await {
            Ok(client) => Some(Opened {
                client,
                control,
                _held: held,
            }),
            Err(_) => {
                let _ = control.cleanup(CLEANUP_GRACE, CLEANUP_KILL).await;
                None
            }
        }
    }

    async fn run(&self, binding: MirrorBinding, repository: u64) -> SyncReport {
        let at = self.wall.now_millis();
        let scopes = [github_scope(repository)];
        let mut audit = MirrorAudit {
            outcome: MirrorOutcome::Unavailable,
            ..MirrorAudit::default()
        };
        if let Some(opened) = self.open(&binding.owner).await {
            let run = MirrorRun {
                store: self.mirrors.as_ref(),
                binding: binding.clone(),
                scopes: &scopes,
                at,
                admitted: None,
                check_only: false,
            };
            let mut ran = MirrorAudit::default();
            if timeout(RUN_TIMEOUT, run.run_into(&opened.client, &mut ran))
                .await
                .is_ok()
            {
                audit = ran;
            }
            opened.finish().await;
        }
        let (outcome, ended) = match audit.outcome {
            MirrorOutcome::Complete => (Some(SyncOutcome::Complete), None),
            MirrorOutcome::Paging => (Some(SyncOutcome::Paging), None),
            MirrorOutcome::Revoked => (Some(SyncOutcome::Unauthorized), Some(RunEnd::Revoked)),
            MirrorOutcome::Unavailable => {
                (Some(SyncOutcome::Unreachable), Some(RunEnd::Unavailable))
            }
            MirrorOutcome::SourceMoved => (None, Some(RunEnd::SourceMoved)),
        };
        let ended = match outcome {
            Some(outcome) => match self.mirrors.mirror_synced(binding, outcome, at).await {
                Ok(Ok(())) => ended,
                Ok(Err(_)) => Some(RunEnd::SourceMoved),
                Err(_) => Some(RunEnd::Unavailable),
            },
            None => ended,
        };
        SyncReport {
            opened: audit.opened,
            followed: audit.followed,
            withdrawn: audit.withdrawn,
            more: audit.outcome == MirrorOutcome::Paging && ended.is_none(),
            ended,
        }
    }
}

pub(crate) struct Opened {
    pub(crate) client: Client,
    control: Box<dyn nessa_sdk::application::agent_execution::providers::HarnessControl>,
    _held: tokio::sync::OwnedMutexGuard<()>,
}

impl Opened {
    pub(crate) async fn finish(mut self) {
        self.client.close().await;
        let _ = self.control.cleanup(CLEANUP_GRACE, CLEANUP_KILL).await;
    }
}

impl GithubMirrors for BuiltInGithub {
    fn sync(&self, binding: MirrorBinding, repository: u64) -> MirrorsFuture<'_> {
        Box::pin(self.run(binding, repository))
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/providers/github_host.rs"]
mod tests;
