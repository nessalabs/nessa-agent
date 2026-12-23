use super::board::Scope;
use super::mcp::{Client, MirrorAudit, MirrorOutcome, MirrorRun};
use super::slot_reads::{self, SlotJob};
use super::writes::{self, ProviderWrite, WriteDecision, WriteJob, WriteOutcome, WriteRefusal};
use super::{
    McpConnections, McpSource, CLEANUP_GRACE, CLEANUP_KILL, EXCHANGE_TIMEOUT, MCP_EXCHANGE_TIMEOUT,
};
use crate::core::local_programs::{LocalPrograms, ProgramStart};
use crate::github::application::{GithubConnections, GithubLease, Renewed};
use futures_util::future::BoxFuture;
use nessa_auth::domain::Owner;
use nessa_issues::application::{
    github_scope, GithubMirrors, MirrorBinding, MirrorStore, MirrorsFuture, ProviderWriteJournal,
    RunEnd, SyncOutcome, SyncReport, WallClock,
};
use nessa_sdk::application::agent_execution::providers::{HarnessControl, HarnessProcess};
use nessa_timer::clock::timeout;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub const PROVIDER_DATA: &str = "NESSA_PROVIDER_DATA";
pub const HANDED_TOKEN: &str = "NESSA_PROVIDER_GITHUB_TOKEN";
pub const HANDED_ACCOUNT: &str = "NESSA_PROVIDER_GITHUB_ACCOUNT";
pub const HANDED_LOGIN: &str = "NESSA_PROVIDER_GITHUB_LOGIN";
const HANDED: [&str; 4] = [PROVIDER_DATA, HANDED_TOKEN, HANDED_ACCOUNT, HANDED_LOGIN];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    SignedOut,
    Busy,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wait {
    Person,
    Sync,
}

pub trait ProviderProcesses: Send + Sync {
    fn start(&self, data: &Path, lease: &GithubLease) -> Result<HarnessProcess, NotStarted>;
}

pub trait GithubSignIns: Send + Sync {
    fn lease(&self) -> Option<GithubLease>;
    fn holds(&self, lease: &GithubLease) -> bool;
    fn renew<'a>(&'a self, lease: &'a GithubLease) -> BoxFuture<'a, Renewed>;
}

impl GithubSignIns for GithubConnections {
    fn lease(&self) -> Option<GithubLease> {
        GithubConnections::lease(self)
    }

    fn holds(&self, lease: &GithubLease) -> bool {
        GithubConnections::holds(self, lease)
    }

    fn renew<'a>(&'a self, lease: &'a GithubLease) -> BoxFuture<'a, Renewed> {
        Box::pin(GithubConnections::renew(self, lease))
    }
}

pub struct ServeGithub {
    executable: PathBuf,
    environment: Vec<(String, String)>,
    programs: Arc<dyn LocalPrograms>,
}

impl ServeGithub {
    pub fn new(
        executable: PathBuf,
        environment: Vec<(String, String)>,
        programs: Arc<dyn LocalPrograms>,
    ) -> Option<Self> {
        executable.is_absolute().then_some(Self {
            executable,
            environment,
            programs,
        })
    }
}

impl ProviderProcesses for ServeGithub {
    fn start(&self, data: &Path, lease: &GithubLease) -> Result<HarnessProcess, NotStarted> {
        let account = &lease.account;
        let token = &lease.token;
        let data = data.to_str().ok_or(NotStarted::Failed)?;
        let mut environment: Vec<(String, String)> = self
            .environment
            .iter()
            .filter(|(name, _)| !HANDED.contains(&name.as_str()))
            .cloned()
            .collect();
        environment.extend([
            (PROVIDER_DATA.to_owned(), data.to_owned()),
            (HANDED_TOKEN.to_owned(), token.expose().to_owned()),
            (HANDED_ACCOUNT.to_owned(), account.id.to_string()),
            (HANDED_LOGIN.to_owned(), account.login.clone()),
        ]);
        self.programs
            .start(ProgramStart {
                executable: &self.executable,
                arguments: &[OsString::from("issue-provider"), OsString::from("github")],
                workspace: Path::new(data),
                environment: &environment,
            })
            .map_err(|_| NotStarted::Failed)
    }
}

pub struct BuiltInGithub {
    processes: Arc<dyn ProviderProcesses>,
    sign_ins: Arc<dyn GithubSignIns>,
    data: PathBuf,
    mirrors: Arc<dyn MirrorStore>,
    journal: Arc<dyn ProviderWriteJournal>,
    run: String,
    connections: McpConnections,
    wall: Arc<dyn WallClock>,
    turns: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<Tenant>>>>,
}

impl BuiltInGithub {
    pub fn new(
        processes: Arc<dyn ProviderProcesses>,
        sign_ins: Arc<dyn GithubSignIns>,
        data: PathBuf,
        mirrors: Arc<dyn MirrorStore>,
        journal: Arc<dyn ProviderWriteJournal>,
        connections: McpConnections,
        wall: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            processes,
            sign_ins,
            data,
            mirrors,
            journal,
            run: uuid::Uuid::new_v4().to_string(),
            connections,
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

    fn turn(&self, directory: &Path) -> Arc<tokio::sync::Mutex<Tenant>> {
        self.turns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(directory.to_path_buf())
            .or_default()
            .clone()
    }

    pub(crate) async fn open(
        &self,
        owner: &Owner,
        wait: Wait,
        lease: &GithubLease,
    ) -> Result<Opened, NotStarted> {
        let directory = self.directory(owner);
        nessa_local_storage::create_directory(&directory).map_err(|_| NotStarted::Failed)?;
        let bound = match wait {
            Wait::Person => EXCHANGE_TIMEOUT,
            Wait::Sync => MCP_EXCHANGE_TIMEOUT,
        };
        let mut held = timeout(bound, self.turn(&directory).lock_owned())
            .await
            .map_err(|_| NotStarted::Busy)?;
        if !held.release().await {
            return Err(NotStarted::Failed);
        }
        let HarnessProcess {
            input,
            output,
            control,
        } = self.processes.start(&directory, lease)?;
        *held = Tenant::Unreleased(control);
        match Client::open(input, output, self.connections.over.as_ref()).await {
            Ok(client) => Ok(Opened {
                client,
                _held: held,
            }),
            Err(_) => {
                held.release().await;
                Err(NotStarted::Failed)
            }
        }
    }

    pub(crate) fn journal(&self) -> Arc<dyn ProviderWriteJournal> {
        self.journal.clone()
    }

    pub(crate) async fn slot_read(
        &self,
        owner: &Owner,
        admitted: impl std::future::Future<Output = bool> + Send,
        mut job: SlotJob,
    ) -> SlotJob {
        let Some(lease) = self.sign_ins.lease() else {
            job.settle(false);
            return job;
        };
        let ran = match self.open(owner, Wait::Person, &lease).await {
            Ok(opened) => {
                let ran = admitted.await
                    && self.sign_ins.holds(&lease)
                    && timeout(
                        MCP_EXCHANGE_TIMEOUT,
                        slot_reads::exchange(&opened.client, &mut job),
                    )
                    .await
                    .is_ok();
                opened.finish().await && ran && self.sign_ins.holds(&lease)
            }
            Err(_) => false,
        };
        job.settle(ran);
        job
    }

    pub(crate) async fn write<'a>(
        &'a self,
        writer: String,
        request: ProviderWrite,
        decide: &'a (dyn Fn() -> BoxFuture<'a, WriteDecision> + Sync),
    ) -> WriteOutcome {
        let owner = request.binding.owner.clone();
        let mut job = WriteJob::new(request, writer, self.wall.now_millis());
        let decided_by = job.decided_by();
        let source = McpSource {
            scopes: Vec::new(),
            mirrors: self.mirrors.clone(),
            journal: self.journal.clone(),
            connections: self.connections.clone(),
            run: self.run.clone(),
        };
        let lease = self.sign_ins.lease();
        let admitted = || -> BoxFuture<'_, bool> {
            let decided_by = decided_by.clone();
            let lease = lease.clone();
            Box::pin(async move {
                let decision = decide().await;
                *decided_by.lock().unwrap_or_else(PoisonError::into_inner) = decision.policies;
                decision.permitted
                    && lease
                        .as_ref()
                        .is_some_and(|lease| self.sign_ins.holds(lease))
            })
        };
        let fence = |_: bool| -> BoxFuture<'_, Option<_>> { Box::pin(async { None }) };
        let opened = match &lease {
            Some(lease) => self.open(&owner, Wait::Person, lease).await,
            None => Err(NotStarted::SignedOut),
        };
        let stopped = match opened {
            Ok(opened) => {
                let scope = Scope {
                    operation: uuid::Uuid::new_v4(),
                    fence: &fence,
                    admitted: &admitted,
                };
                let _ = timeout(
                    MCP_EXCHANGE_TIMEOUT,
                    writes::exchange(&opened.client, &mut job, &source, Some(scope)),
                )
                .await;
                opened.finish().await;
                None
            }
            Err(_) => Some(WriteOutcome::Refused(WriteRefusal::Unavailable)),
        };
        job.finish(
            self.journal.as_ref(),
            &self.run,
            stopped,
            self.wall.now_millis(),
        )
        .await
    }

    async fn run(&self, binding: MirrorBinding, repository: u64) -> SyncReport {
        let at = self.wall.now_millis();
        let scopes = [github_scope(repository)];
        let mut audit = MirrorAudit {
            outcome: MirrorOutcome::Unavailable,
            ..MirrorAudit::default()
        };
        let mut signed_out = false;
        let mut renewed = false;
        match self.sign_ins.lease() {
            None => signed_out = true,
            Some(lease) => match self.open(&binding.owner, Wait::Sync, &lease).await {
                Err(NotStarted::SignedOut) => signed_out = true,
                Err(NotStarted::Busy | NotStarted::Failed) => {}
                Ok(opened) => {
                    let verdict = Mutex::new(None);
                    let admitted = || -> BoxFuture<'_, bool> {
                        let held = self.sign_ins.holds(&lease);
                        Box::pin(async move { held })
                    };
                    let confirm = || -> BoxFuture<'_, bool> {
                        Box::pin(async {
                            let answer = self.sign_ins.renew(&lease).await;
                            let real = matches!(answer, Renewed::Valid);
                            *verdict.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
                            real
                        })
                    };
                    let run = MirrorRun {
                        store: self.mirrors.as_ref(),
                        binding: binding.clone(),
                        scopes: &scopes,
                        at,
                        admitted: Some(&admitted),
                        confirm_revoked: Some(&confirm),
                        check_only: false,
                    };
                    let mut ran = MirrorAudit::default();
                    let finished =
                        timeout(MCP_EXCHANGE_TIMEOUT, run.run_into(&opened.client, &mut ran))
                            .await
                            .is_ok();
                    if !finished {
                        ran.outcome = MirrorOutcome::Unavailable;
                    }
                    audit = ran;
                    opened.finish().await;
                    match verdict.into_inner().unwrap_or_else(PoisonError::into_inner) {
                        Some(Renewed::Gone) => signed_out = true,
                        Some(Renewed::Refreshed(_)) => renewed = true,
                        _ => {}
                    }
                    if !self.sign_ins.holds(&lease) {
                        signed_out = true;
                    }
                }
            },
        }
        let (outcome, ended) = if signed_out {
            (Some(SyncOutcome::NotConnected), Some(RunEnd::SignedOut))
        } else if renewed {
            (None, None)
        } else {
            let ended = match audit.outcome {
                MirrorOutcome::Complete | MirrorOutcome::Paging => None,
                MirrorOutcome::Revoked => Some(RunEnd::Revoked),
                MirrorOutcome::Unavailable => Some(RunEnd::Unavailable),
                MirrorOutcome::SourceMoved => Some(RunEnd::SourceMoved),
            };
            (audit.outcome.recorded(), ended)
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
            more: (renewed || audit.outcome == MirrorOutcome::Paging) && ended.is_none(),
            ended,
        }
    }
}

pub(crate) struct Opened {
    pub(crate) client: Client,
    _held: tokio::sync::OwnedMutexGuard<Tenant>,
}

#[derive(Default)]
pub(crate) enum Tenant {
    #[default]
    Idle,
    Unreleased(Box<dyn HarnessControl>),
}

impl Tenant {
    async fn release(&mut self) -> bool {
        let Self::Unreleased(control) = self else {
            return true;
        };
        if control.cleanup(CLEANUP_GRACE, CLEANUP_KILL).await.is_err() {
            return false;
        }
        *self = Self::Idle;
        true
    }
}

impl Opened {
    pub(crate) async fn finish(self) -> bool {
        let Self {
            client,
            _held: mut held,
        } = self;
        client.close().await;
        held.release().await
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
