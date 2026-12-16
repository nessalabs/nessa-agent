use super::ports::{IssueStore, NewIssue, Opening, StoreError, WallClock};
use super::source_ports::{
    ExternalIssues, Fenced, GithubSource, Look, OutsideIssue, OutsideState, Scan, Seeing,
    SourceError, SourceKind, SourceRow, SourceState, SourceStore, SyncOutcome,
};
use crate::domain::{
    tracker_text, tracker_title, Actor, Change, Entry, EntryId, EntryKind, ExternalIssue,
    ExternalSource, GithubRepo, Issue, IssueEvent, IssueId, IssueNumber, Labels, PersonMove,
    Priority, ProjectId, Seen, Status, Tally,
};
use nessa_auth::application::owner_moves::OwnersSteady;
use nessa_auth::domain::Owner;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
};

pub const PAGES_PER_RUN: u32 = 10;
pub const SCAN_MARGIN_SECONDS: i64 = 5 * 60;
pub const MAX_SCAN_ENTRIES: u32 = 100_000;
pub const SWEEP_PAGE: usize = 50;
pub const SWEEP_EVERY_MS: i64 = 60 * 60 * 1000;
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
    pub created: usize,
    pub closed: usize,
    pub canceled: usize,
    pub reopened: usize,
    pub renamed: usize,
    pub bodies_taken: usize,
    pub gone: usize,
    pub skipped: usize,
    pub rescans: usize,
    pub more: bool,
    pub ended: Option<RunEnd>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    SourceMoved,
    Tracker(SourceError),
    Unavailable,
    TooManyChanges,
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
    issues: Arc<dyn IssueStore>,
    store: Arc<dyn SourceStore>,
    tracker: Option<Arc<dyn ExternalIssues>>,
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

enum Applied {
    Done,
    Skipped,
    Moved,
}

impl IssueSources {
    pub fn new(
        issues: Arc<dyn IssueStore>,
        store: Arc<dyn SourceStore>,
        tracker: Option<Arc<dyn ExternalIssues>>,
        clock: Arc<dyn WallClock>,
        notifier: Arc<dyn SourceNotifier>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            issues,
            store,
            tracker,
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
        let tracker = self
            .tracker
            .as_ref()
            .ok_or(SourceRefused::Source(SourceError::NotConnected))?;
        let identity = tracker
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
        let Some(me) = self.me.upgrade() else {
            return;
        };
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
            let report = self.run_once(owner.clone(), project.clone()).await;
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
        let mut report = SyncReport::default();
        let row = match self.store.source(owner.clone(), project.clone()).await {
            Ok(Some(row)) => row,
            Ok(None) => return report,
            Err(_) => {
                report.ended = Some(RunEnd::Unavailable);
                return report;
            }
        };
        let Some(github) = row.syncing().cloned() else {
            return report;
        };
        let run = Run {
            sources: self,
            owner,
            project,
            version: row.version,
            github,
        };
        let Some(tracker) = self.tracker.clone() else {
            run.end(&mut report, SourceError::NotConnected).await;
            return report;
        };
        if !run.read(&*tracker, &row, &mut report).await {
            return report;
        }
        let now = self.clock.now_millis();
        let sweep_due = row
            .swept_at
            .is_none_or(|at| now.saturating_sub(at) >= SWEEP_EVERY_MS);
        if !report.more && sweep_due && !run.sweep(&*tracker, &row, &mut report).await {
            return report;
        }
        let outcome = if report.more {
            SyncOutcome::Paging
        } else {
            SyncOutcome::Complete
        };
        let synced = !report.more;
        run.finish(&mut report, outcome, synced).await;
        report
    }
}

struct Run<'a> {
    sources: &'a IssueSources,
    owner: Owner,
    project: ProjectId,
    version: u64,
    github: GithubSource,
}

impl Run<'_> {
    fn now(&self) -> i64 {
        self.sources.clock.now_millis()
    }

    fn fenced(
        &self,
        report: &mut SyncReport,
        result: Result<Result<(), Fenced>, StoreError>,
    ) -> bool {
        match result {
            Ok(Ok(())) => true,
            Ok(Err(_)) => {
                report.ended = Some(RunEnd::SourceMoved);
                false
            }
            Err(_) => {
                report.ended = Some(RunEnd::Unavailable);
                false
            }
        }
    }

    async fn finish(&self, report: &mut SyncReport, outcome: SyncOutcome, synced: bool) {
        let finished = self
            .sources
            .store
            .finish(
                self.owner.clone(),
                self.project.clone(),
                self.version,
                outcome,
                self.now(),
                synced,
            )
            .await;
        self.fenced(report, finished);
    }

    async fn end(&self, report: &mut SyncReport, error: SourceError) {
        report.ended = Some(RunEnd::Tracker(error));
        report.more = false;
        self.finish(report, error.into(), false).await;
    }

    async fn read(
        &self,
        tracker: &dyn ExternalIssues,
        row: &SourceRow,
        report: &mut SyncReport,
    ) -> bool {
        let mut starting = row.scan.is_none();
        let mut scan = row.scan.unwrap_or(Scan {
            since: row.watermark,
            began: self.now() / 1000 - SCAN_MARGIN_SECONDS,
            offset: 0,
            last: None,
            floor: None,
        });
        let mut read = row.read;
        for _ in 0..PAGES_PER_RUN {
            if scan.offset >= MAX_SCAN_ENTRIES {
                report.more = false;
                report.ended = Some(RunEnd::TooManyChanges);
                let advanced = self.save(row.watermark, None, read).await;
                if self.fenced(report, advanced) {
                    self.finish(report, SyncOutcome::TooManyChanges, false)
                        .await;
                }
                return false;
            }
            let changed = match tracker
                .changed(self.github.repo_id, scan.since, scan.offset)
                .await
            {
                Ok(changed) => changed,
                Err(error) => {
                    self.end(report, error).await;
                    return false;
                }
            };
            if std::mem::take(&mut starting) {
                if let Some(server_time) = changed.server_time {
                    scan.began = server_time - SCAN_MARGIN_SECONDS;
                }
            }
            let moved = match scan.last {
                None => false,
                Some(last) => match tracker
                    .number_before(self.github.repo_id, scan.since, scan.offset)
                    .await
                {
                    Ok(before) => before != Some(last),
                    Err(error) => {
                        self.end(report, error).await;
                        return false;
                    }
                },
            };
            for issue in &changed.issues {
                read += 1;
                match self.apply(issue, report).await {
                    Ok(Applied::Done) => {}
                    Ok(Applied::Skipped) => {
                        report.skipped += 1;
                        scan.floor = Some(
                            scan.floor
                                .map_or(issue.updated_at, |floor| floor.min(issue.updated_at)),
                        );
                    }
                    Ok(Applied::Moved) => {
                        report.ended = Some(RunEnd::SourceMoved);
                        return false;
                    }
                    Err(_) => {
                        report.ended = Some(RunEnd::Unavailable);
                        return false;
                    }
                }
            }
            if moved {
                report.rescans += 1;
            }
            let (watermark, going_on) = if scan.advance(&changed, moved) {
                (row.watermark, Some(scan))
            } else {
                (Some(scan.watermark()), None)
            };
            let advanced = self.save(watermark, going_on, read).await;
            if !self.fenced(report, advanced) {
                return false;
            }
            self.sources
                .notifier
                .source_changed(&self.owner, &self.project);
            report.more = going_on.is_some();
            if going_on.is_none() {
                break;
            }
        }
        true
    }

    async fn save(
        &self,
        watermark: Option<i64>,
        scan: Option<Scan>,
        read: u64,
    ) -> Result<Result<(), Fenced>, StoreError> {
        self.sources
            .store
            .advance(
                self.owner.clone(),
                self.project.clone(),
                self.version,
                watermark,
                scan,
                read,
            )
            .await
    }

    fn entries(&self, issue: &IssueId, change: &Change) -> Vec<Entry> {
        change
            .events
            .iter()
            .map(|event| Entry {
                id: EntryId::mint(),
                issue: issue.clone(),
                at: change.issue.updated_at,
                author: Actor::Tracker(ExternalSource::Github),
                kind: EntryKind::Event(event.clone()),
            })
            .collect()
    }

    fn reference(&self, number: u64) -> Option<ExternalIssue> {
        self.github
            .name
            .issue(number)
            .ok()
            .map(ExternalIssue::Github)
    }

    async fn apply(
        &self,
        outside: &OutsideIssue,
        report: &mut SyncReport,
    ) -> Result<Applied, StoreError> {
        let store = &self.sources.store;
        let text = tracker_text(&outside.body, &outside.url);
        let seeing = Seeing {
            repo_id: self.github.repo_id,
            number: outside.number,
            seen: outside.state.seen(),
            updated_at: outside.updated_at,
            body_hash: text.hash.clone(),
        };
        let link = store
            .mirror(
                self.owner.clone(),
                self.project.clone(),
                self.github.repo_id,
                outside.number,
            )
            .await?;
        let Some(link) = link else {
            if outside.state != OutsideState::Open {
                return Ok(Applied::Done);
            }
            let Some(reference) = self.reference(outside.number) else {
                return Ok(Applied::Done);
            };
            let now = self.now();
            let id = IssueId::mint();
            let issue = Issue {
                id: id.clone(),
                number: IssueNumber::new(1).map_err(|_| StoreError::Unavailable)?,
                project: self.project.clone(),
                title: tracker_title(&outside.title),
                description: text.description,
                status: Status::Todo,
                priority: Priority::None,
                labels: Labels::default(),
                parent: None,
                external: vec![reference.clone()],
                mirror_of: Some(reference),
                created_by: Actor::Tracker(ExternalSource::Github),
                created_at: now,
                updated_at: now,
                version: 0,
                change_seq: 0,
                description_source_bytes: text.cut_from,
                lead: None,
                helpers: Vec::new(),
                tally: Tally::default(),
            };
            let opened = Entry {
                id: EntryId::mint(),
                issue: id,
                at: now,
                author: Actor::Tracker(ExternalSource::Github),
                kind: EntryKind::Event(IssueEvent::Opened(Box::new(issue.opened()))),
            };
            let new = NewIssue {
                issue,
                opened,
                only_if: Opening::Mirror,
            };
            return Ok(
                match store
                    .open_mirror(
                        self.owner.clone(),
                        self.project.clone(),
                        self.version,
                        new,
                        seeing,
                    )
                    .await?
                {
                    Ok(_) => {
                        report.created += 1;
                        Applied::Done
                    }
                    Err(Fenced::SourceMoved) => Applied::Moved,
                    Err(Fenced::Stale | Fenced::Taken) => Applied::Skipped,
                },
            );
        };
        if outside.updated_at < link.seen_updated_at {
            return Ok(Applied::Done);
        }
        let Some(mirror) = self
            .sources
            .issues
            .read(self.owner.clone(), link.issue.clone())
            .await?
        else {
            return Ok(Applied::Done);
        };
        let now = self.now().max(mirror.updated_at);
        let open = !mirror.status.is_closed();
        let moved = match (link.seen, outside.state, open) {
            (Seen::Open, OutsideState::Closed, true) => Some((PersonMove::Close, 0)),
            (Seen::Open, OutsideState::NotPlanned, true) => Some((PersonMove::Cancel, 1)),
            (Seen::Closed | Seen::Gone, OutsideState::Open, false) => Some((PersonMove::Reopen, 2)),
            _ => None,
        };
        let mut change: Option<Change> = None;
        if let Some((to, _)) = moved {
            change = mirror.person_move(mirror.version, to, now).ok();
        }
        let title = tracker_title(&outside.title);
        let title = (title != mirror.title).then_some(title);
        let body = text.hash != link.body_hash && text.description != mirror.description;
        let renamed = title.is_some();
        if renamed || body {
            let from = change.as_ref().map_or(&mirror, |change| &change.issue);
            if let Ok(edited) =
                from.take_from_tracker(from.version, title, body.then_some(&text), now)
            {
                change = Some(match change {
                    None => edited,
                    Some(first) => merge(first, edited),
                });
            }
        }
        if change.is_none() && link.seen == seeing.seen && link.body_hash == seeing.body_hash {
            return Ok(Applied::Done);
        }
        let entries = change
            .as_ref()
            .map(|change| self.entries(&mirror.id, change))
            .unwrap_or_default();
        let followed = store
            .follow(
                self.owner.clone(),
                self.project.clone(),
                self.version,
                change.map(|change| (mirror.version, change, entries)),
                seeing,
            )
            .await?;
        Ok(match followed {
            Ok(Some(_)) => {
                match moved.map(|(_, kind)| kind) {
                    Some(0) => report.closed += 1,
                    Some(1) => report.canceled += 1,
                    Some(_) => report.reopened += 1,
                    None => {}
                }
                report.renamed += usize::from(renamed);
                report.bodies_taken += usize::from(body);
                Applied::Done
            }
            Ok(None) => Applied::Done,
            Err(Fenced::SourceMoved) => Applied::Moved,
            Err(Fenced::Stale | Fenced::Taken) => Applied::Skipped,
        })
    }

    async fn sweep(
        &self,
        tracker: &dyn ExternalIssues,
        row: &SourceRow,
        report: &mut SyncReport,
    ) -> bool {
        let store = &self.sources.store;
        let page = match store
            .sweep_page(
                self.owner.clone(),
                self.project.clone(),
                self.github.repo_id,
                row.sweep_after,
                SWEEP_PAGE,
            )
            .await
        {
            Ok(page) => page,
            Err(_) => {
                report.ended = Some(RunEnd::Unavailable);
                return false;
            }
        };
        match tracker.repository(self.github.repo_id).await {
            Ok(identity) if identity.name != self.github.name => {
                let renamed = store
                    .rename(
                        self.owner.clone(),
                        self.project.clone(),
                        self.version,
                        identity.name,
                    )
                    .await;
                if !self.fenced(report, renamed) {
                    return false;
                }
            }
            Ok(_) => {}
            Err(error) => {
                self.end(report, error).await;
                return false;
            }
        }
        let mut after = row.sweep_after;
        for (number, mirror) in &page {
            after = *number;
            match tracker.issue(self.github.repo_id, *number).await {
                Ok(Look::Found(outside)) => {
                    match self.apply(&outside, report).await {
                        Ok(Applied::Moved) => {
                            report.ended = Some(RunEnd::SourceMoved);
                            return false;
                        }
                        Ok(Applied::Skipped) => report.skipped += 1,
                        Ok(Applied::Done) => {}
                        Err(_) => {
                            report.ended = Some(RunEnd::Unavailable);
                            return false;
                        }
                    }
                    continue;
                }
                Ok(Look::Moved) | Err(_) => {
                    report.skipped += 1;
                    continue;
                }
                Ok(Look::Missing) => {}
            }
            if tracker.repository(self.github.repo_id).await.is_err() {
                report.skipped += 1;
                continue;
            }
            let now = self.now().max(mirror.updated_at);
            let Ok(change) = mirror.person_move(mirror.version, PersonMove::Cancel, now) else {
                continue;
            };
            let entries = self.entries(&mirror.id, &change);
            let link = match store
                .mirror(
                    self.owner.clone(),
                    self.project.clone(),
                    self.github.repo_id,
                    *number,
                )
                .await
            {
                Ok(Some(link)) => link,
                Ok(None) => continue,
                Err(_) => {
                    report.ended = Some(RunEnd::Unavailable);
                    return false;
                }
            };
            let seeing = Seeing {
                repo_id: self.github.repo_id,
                number: *number,
                seen: Seen::Gone,
                updated_at: link.seen_updated_at,
                body_hash: link.body_hash,
            };
            match store
                .follow(
                    self.owner.clone(),
                    self.project.clone(),
                    self.version,
                    Some((mirror.version, change, entries)),
                    seeing,
                )
                .await
            {
                Ok(Ok(_)) => report.gone += 1,
                Ok(Err(Fenced::SourceMoved)) => {
                    report.ended = Some(RunEnd::SourceMoved);
                    return false;
                }
                Ok(Err(_)) => report.skipped += 1,
                Err(_) => {
                    report.ended = Some(RunEnd::Unavailable);
                    return false;
                }
            }
        }
        if page.len() < SWEEP_PAGE {
            after = 0;
        }
        let swept = store
            .swept(
                self.owner.clone(),
                self.project.clone(),
                self.version,
                self.now(),
                after,
            )
            .await;
        self.fenced(report, swept)
    }
}

fn merge(first: Change, mut second: Change) -> Change {
    second.issue.version = first.issue.version;
    let mut events = first.events;
    events.append(&mut second.events);
    let mut ended = first.ended;
    ended.append(&mut second.ended);
    Change {
        issue: second.issue,
        events,
        ended,
    }
}

#[cfg(test)]
#[path = "../../tests/application/sync.rs"]
mod tests;
