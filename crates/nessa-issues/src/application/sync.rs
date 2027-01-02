use super::mirrors::{MirrorBinding, GITHUB_REGISTRATION};
use super::ports::{StoreError, WallClock};
use super::source_ports::{
    GithubRepos, GithubSource, SourceError, SourceKind, SourceRow, SourceState, SourceStore,
};
use crate::domain::{GithubRepo, ProjectId};
use nessa_auth_ports::application::owner_moves::OwnersSteady;
use nessa_auth_ports::domain::Owner;
use nessa_timer::again::contained;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError, Weak},
};

pub const PENDING_FOR_MS: i64 = 24 * 60 * 60 * 1000;

pub const TIMER_MINUTES: u64 = 15;
pub const FIRST_WITHIN_MINUTES: u64 = 5;

pub fn due(owner: &Owner, project: &ProjectId, minute: u64) -> bool {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    owner.hash(&mut hasher);
    project.hash(&mut hasher);
    let offset = hasher.finish();
    if minute < FIRST_WITHIN_MINUTES {
        return offset % FIRST_WITHIN_MINUTES == minute;
    }
    offset.wrapping_add(minute).is_multiple_of(TIMER_MINUTES)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceRefused {
    NotExternal,
    Pending,
    Stale,
    Source(SourceError),
    Unavailable,
}

impl From<StoreError> for SourceRefused {
    fn from(_: StoreError) -> Self {
        Self::Unavailable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerState {
    Off,
    Idle,
    Syncing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceView {
    pub kind: SourceKind,
    pub state: SourceState,
    pub runner: RunnerState,
    pub row: Option<SourceRow>,
}

impl SourceView {
    fn of(row: Option<SourceRow>, running: bool) -> Self {
        let (kind, state) = row
            .as_ref()
            .map_or((SourceKind::Nessa, SourceState::Armed), |row| {
                (row.kind.clone(), row.state)
            });
        let runner = match row.as_ref().and_then(SourceRow::syncing) {
            None => RunnerState::Off,
            Some(_) if running => RunnerState::Syncing,
            Some(_) => RunnerState::Idle,
        };
        Self {
            kind,
            state,
            runner,
            row,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncReport {
    pub opened: usize,
    pub followed: usize,
    pub withdrawn: usize,
    pub more: bool,
    pub ended: Option<RunEnd>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    SourceMoved,
    SignedOut,
    Revoked,
    Unavailable,
}

pub type MirrorsFuture<'a> = Pin<Box<dyn Future<Output = SyncReport> + Send + 'a>>;

pub trait GithubMirrors: Send + Sync {
    fn sync(&self, binding: MirrorBinding, repository: u64) -> MirrorsFuture<'_>;
}

pub trait SourceNotifier: Send + Sync {
    fn source_changed(&self, owner: &Owner, project: &ProjectId);
}

pub struct Quiet;

impl SourceNotifier for Quiet {
    fn source_changed(&self, _: &Owner, _: &ProjectId) {}
}

type Key = (Owner, ProjectId);

#[derive(Debug, Default)]
struct Runner {
    reading: bool,
    again: bool,
}

pub struct IssueSources {
    store: Arc<dyn SourceStore>,
    repos: Option<Arc<dyn GithubRepos>>,
    mirrors: Option<Arc<dyn GithubMirrors>>,
    clock: Arc<dyn WallClock>,
    notifier: Arc<dyn SourceNotifier>,
    runners: Mutex<HashMap<Key, Runner>>,
    making: Mutex<HashMap<Key, Arc<tokio::sync::Mutex<()>>>>,
    autorun: std::sync::atomic::AtomicBool,
    me: Weak<IssueSources>,
}

pub struct Making {
    sources: Weak<IssueSources>,
    key: Key,
    turn: Arc<tokio::sync::Mutex<()>>,
    held: Option<tokio::sync::OwnedMutexGuard<()>>,
}

impl Drop for Making {
    fn drop(&mut self) {
        drop(self.held.take());
        let Some(sources) = self.sources.upgrade() else {
            return;
        };
        let mut making = sources
            .making
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&self.turn) == 2 {
            making.remove(&self.key);
        }
    }
}

impl IssueSources {
    pub fn new(
        store: Arc<dyn SourceStore>,
        repos: Option<Arc<dyn GithubRepos>>,
        mirrors: Option<Arc<dyn GithubMirrors>>,
        clock: Arc<dyn WallClock>,
        notifier: Arc<dyn SourceNotifier>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            store,
            repos,
            mirrors,
            clock,
            notifier,
            runners: Mutex::new(HashMap::new()),
            making: Mutex::new(HashMap::new()),
            autorun: std::sync::atomic::AtomicBool::new(true),
            me: me.clone(),
        })
    }

    pub fn checkpoint(
        &self,
        binding: super::provider::Binding,
    ) -> super::ports::IssueFuture<'_, super::provider::Checkpoint> {
        self.store.checkpoint(binding)
    }
    pub fn mirrors_changed(&self, owner: &Owner, project: &ProjectId) {
        self.notifier.source_changed(owner, project);
    }

    pub async fn apply_page(
        &self,
        binding: super::provider::Binding,
        before: super::provider::Checkpoint,
        page: super::provider::ShareablePage,
    ) -> Result<(), StoreError> {
        self.store.apply_page(binding.clone(), before, page).await?;
        self.notifier
            .source_changed(&binding.owner, &binding.project);
        Ok(())
    }

    pub async fn making(&self, owner: Owner, project: ProjectId) -> Making {
        let key = (owner, project);
        let turn = self
            .making
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key.clone())
            .or_default()
            .clone();
        let held = turn.clone().lock_owned().await;
        Making {
            sources: self.me.clone(),
            key,
            turn,
            held: Some(held),
        }
    }

    #[doc(hidden)]
    pub fn set_autorun(&self, on: bool) {
        self.autorun.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    fn running(&self, key: &Key) -> bool {
        self.runners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(key)
    }

    pub async fn view(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<SourceView, SourceRefused> {
        let row = self.store.source(owner.clone(), project.clone()).await?;
        Ok(SourceView::of(row, self.running(&(owner, project))))
    }

    pub async fn arm(&self, owner: Owner, project: ProjectId) -> Result<SourceView, SourceRefused> {
        self.arm_as(owner, project, None).await
    }

    pub async fn arm_made(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
    ) -> Result<SourceView, SourceRefused> {
        self.arm_as(owner, project, Some(kind)).await
    }

    async fn arm_as(
        &self,
        owner: Owner,
        project: ProjectId,
        made: Option<SourceKind>,
    ) -> Result<SourceView, SourceRefused> {
        let at = self.clock.now_millis();
        if let Some(armed) = self
            .store
            .arm(owner.clone(), project.clone(), made, at)
            .await?
        {
            if armed.syncing().is_some() {
                self.trigger(owner.clone(), project.clone());
            }
            self.notifier.source_changed(&owner, &project);
        }
        self.view(owner, project).await
    }

    pub async fn pending(&self, owner: Owner, project: ProjectId) -> Result<bool, SourceRefused> {
        Ok(self
            .store
            .source(owner, project)
            .await?
            .is_some_and(|row| row.state == SourceState::Pending))
    }

    async fn resolve(&self, repository: &GithubRepo) -> Result<GithubSource, SourceRefused> {
        let repos = self
            .repos
            .as_ref()
            .ok_or(SourceRefused::Source(SourceError::NotConnected))?;
        let identity = repos
            .resolve(repository)
            .await
            .map_err(SourceRefused::Source)?;
        Ok(GithubSource {
            repo_id: identity.id,
            name: identity.name,
        })
    }

    pub async fn set(
        &self,
        owner: Owner,
        project: ProjectId,
        repository: Option<GithubRepo>,
        expected: Option<u64>,
        _steady: &OwnersSteady,
    ) -> Result<SourceView, SourceRefused> {
        let kind = match &repository {
            None => SourceKind::Nessa,
            Some(repository) => SourceKind::Github(self.resolve(repository).await?),
        };
        self.select(owner, project, kind, expected, _steady).await
    }

    pub async fn select_provider(
        &self,
        owner: Owner,
        project: ProjectId,
        registration: uuid::Uuid,
        expected: u64,
        steady: &OwnersSteady,
    ) -> Result<SourceView, SourceRefused> {
        self.select(
            owner,
            project,
            SourceKind::Provider(registration),
            Some(expected),
            steady,
        )
        .await
    }

    async fn select(
        &self,
        owner: Owner,
        project: ProjectId,
        kind: SourceKind,
        expected: Option<u64>,
        _steady: &OwnersSteady,
    ) -> Result<SourceView, SourceRefused> {
        let row = self
            .store
            .put_source(
                owner.clone(),
                project.clone(),
                kind,
                expected,
                self.clock.now_millis(),
            )
            .await?
            .map_err(|_| SourceRefused::Stale)?;
        if row.syncing().is_some() {
            self.trigger(owner.clone(), project.clone());
        }
        self.notifier.source_changed(&owner, &project);
        self.view(owner, project).await
    }

    pub async fn put_pending(
        &self,
        owner: Owner,
        project: ProjectId,
        repository: &GithubRepo,
    ) -> Result<SourceView, SourceRefused> {
        let kind = SourceKind::Github(self.resolve(repository).await?);
        let row = self
            .store
            .put_pending(owner, project, kind, self.clock.now_millis())
            .await?;
        Ok(SourceView::of(Some(row), false))
    }

    pub async fn drop_pending(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<(), SourceRefused> {
        Ok(self.store.drop_pending(owner, project).await?)
    }

    pub async fn sweep_pending(&self) -> Result<usize, SourceRefused> {
        let before = self.clock.now_millis() - PENDING_FOR_MS;
        Ok(self.store.sweep_pending(before).await?)
    }

    pub async fn sync(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<SourceView, SourceRefused> {
        let row = self.store.source(owner.clone(), project.clone()).await?;
        match row.as_ref().map(|row| (&row.kind, row.state)) {
            None | Some((SourceKind::Nessa, _)) => Err(SourceRefused::NotExternal),
            Some((_, SourceState::Pending)) => Err(SourceRefused::Pending),
            Some((SourceKind::Provider(_), _)) => Err(SourceRefused::Unavailable),
            Some(_) => {
                self.trigger(owner.clone(), project.clone());
                Ok(SourceView::of(row, true))
            }
        }
    }

    pub async fn armed(&self) -> Result<Vec<(Owner, ProjectId, u64)>, SourceRefused> {
        Ok(self.store.armed_github().await?)
    }

    pub async fn tick(&self, minute: u64) -> Result<usize, SourceRefused> {
        if minute.is_multiple_of(60) {
            self.sweep_pending().await?;
        }
        let mut woken = 0;
        for (owner, project, _) in self.armed().await? {
            if due(&owner, &project, minute) {
                self.trigger(owner, project);
                woken += 1;
            }
        }
        Ok(woken)
    }

    pub async fn wake_repository(&self, repo_id: u64) -> Result<usize, SourceRefused> {
        let mut woken = 0;
        for (owner, project, id) in self.armed().await? {
            if id == repo_id {
                self.trigger(owner, project);
                woken += 1;
            }
        }
        Ok(woken)
    }

    pub fn trigger(&self, owner: Owner, project: ProjectId) {
        if !self.autorun.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let key = (owner, project);
        {
            let mut runners = self.runners.lock().unwrap_or_else(PoisonError::into_inner);
            match runners.get_mut(&key) {
                Some(runner) if runner.reading => {
                    runner.again = true;
                    return;
                }
                Some(_) => return,
                None => {
                    runners.insert(key.clone(), Runner::default());
                }
            }
        }
        tokio::spawn(async move { me.runner(key).await });
    }

    async fn runner(self: Arc<Self>, key: Key) {
        let (owner, project) = key.clone();
        self.notifier.source_changed(&owner, &project);
        loop {
            if let Some(runner) = self
                .runners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_mut(&key)
            {
                runner.reading = true;
            }
            let run = self.run_once(owner.clone(), project.clone());
            let report = contained(run).await.unwrap_or_else(|crash| {
                tracing::warn!(reason = %crash, "syncing an issue source crashed");
                SyncReport {
                    ended: Some(RunEnd::Unavailable),
                    ..SyncReport::default()
                }
            });
            tracing::debug!(?report, "issue source synced");
            let mut runners = self.runners.lock().unwrap_or_else(PoisonError::into_inner);
            let again = runners.get_mut(&key).is_some_and(|runner| {
                let again = runner.again || (report.more && report.ended.is_none());
                runner.again = false;
                runner.reading = false;
                again
            });
            if !again {
                runners.remove(&key);
                break;
            }
        }
        self.notifier.source_changed(&owner, &project);
    }

    pub async fn run_once(&self, owner: Owner, project: ProjectId) -> SyncReport {
        let row = match self.store.source(owner.clone(), project.clone()).await {
            Ok(Some(row)) => row,
            Ok(None) => return SyncReport::default(),
            Err(_) => {
                return SyncReport {
                    ended: Some(RunEnd::Unavailable),
                    ..SyncReport::default()
                }
            }
        };
        let Some(github) = row.syncing() else {
            return SyncReport::default();
        };
        let Some(mirrors) = self.mirrors.as_ref() else {
            return SyncReport {
                ended: Some(RunEnd::Unavailable),
                ..SyncReport::default()
            };
        };
        let binding = MirrorBinding {
            owner: owner.clone(),
            project: project.clone(),
            registration: GITHUB_REGISTRATION.to_owned(),
            version: row.version,
        };
        let report = mirrors.sync(binding, github.repo_id).await;
        if report.opened + report.followed + report.withdrawn > 0 {
            self.notifier.source_changed(&owner, &project);
        }
        report
    }
}

#[cfg(test)]
#[path = "../../tests/application/sync.rs"]
mod tests;
