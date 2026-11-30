//! A project's issue source, and the runner that keeps its mirrors in step
//! with a GitHub repository, read only.
//!
//! ```text
//! setSource / sync / timer / live event ──▶ trigger ──▶ one runner per (owner, project)
//!   runner ──▶ SourceStore.source (version v) ──▶ ExternalIssues.changed since cursor
//!          ──▶ per issue: SourceStore.open_mirror / follow at v (refused once v moved on)
//!          ──▶ SourceStore.advance at v ──▶ sweep (issue, then repository) ──▶ finish at v
//! ```
//! Arrows are calls. The runner only saves work: every write names the
//! source version the run read, and the store refuses it once that moved
//! on. The statecharts are `docs/state/services/gateway/issue-source-sync.md`
//! and `issue-mirror-follow.md`; their models are `IssueSourceSync.tla` and
//! `IssueMirrorFollow.tla`.
use super::ports::{IssueStore, NewIssue, Opening, StoreError, WallClock};
use super::source_ports::{
    ExternalIssues, Fenced, GithubSource, Look, OutsideIssue, OutsideState, Scan, Seeing,
    SourceError, SourceKind, SourceRow, SourceState, SourceStore, SyncOutcome,
};
use crate::domain::{
    tracker_text, tracker_title, Actor, Change, Entry, EntryId, EntryKind, ExternalIssue,
    ExternalSource, GithubRepo, Issue, IssueEvent, IssueId, IssueNumber, Labels, Owner, PersonMove,
    Priority, ProjectId, Seen, Status, Tally,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
};

/// Pages one run reads before it saves its place and goes again.
pub const PAGES_PER_RUN: u32 = 10;
/// How far a scan's start is set back, for the clocks of Nessa and the
/// tracker to differ by: what changes from then on is listed again.
pub const SCAN_MARGIN_SECONDS: i64 = 5 * 60;
/// The most entries one scan lists. Past it the scan starts over, told as
/// [`SyncOutcome::TooManyChanges`].
pub const MAX_SCAN_ENTRIES: u32 = 100_000;
/// Mirrors one sweep looks at.
pub const SWEEP_PAGE: usize = 50;
/// How often a project's deletion sweep runs, at most.
pub const SWEEP_EVERY_MS: i64 = 60 * 60 * 1000;
/// A pending source whose project was never made is removed after this.
pub const PENDING_FOR_MS: i64 = 24 * 60 * 60 * 1000;

/// How often the timer wakes a GitHub project's sync, in minutes.
pub const TIMER_MINUTES: u64 = 15;
/// After a restart, every project is woken within this many minutes.
pub const FIRST_WITHIN_MINUTES: u64 = 5;

/// Whether the timer wakes this project at `minute` after startup. Each
/// project has its own offset, so a gateway's projects are spread over the
/// period rather than all read at once.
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

/// Why a source request was not carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceRefused {
    /// The project takes its issues from Nessa: there is nothing to sync.
    NotExternal,
    /// The project is still being made.
    Pending,
    /// The request named a source version that is no longer current.
    Stale,
    /// The tracker could not resolve the repository.
    Source(SourceError),
    /// The store could not answer.
    Unavailable,
}

impl From<StoreError> for SourceRefused {
    fn from(_: StoreError) -> Self {
        Self::Unavailable
    }
}

/// Whether the project's runner is at work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerState {
    /// The source is Nessa's, or still pending: nothing syncs it.
    Off,
    Idle,
    Syncing,
}

/// A project's source and how its syncs stand.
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

/// What one run changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncReport {
    pub created: usize,
    pub closed: usize,
    pub canceled: usize,
    pub reopened: usize,
    pub renamed: usize,
    pub bodies_taken: usize,
    pub gone: usize,
    /// Changes that lost a race with another write, and reads that failed
    /// in the sweep; the next run tries them again.
    pub skipped: usize,
    /// Times the scan started over because an entry before it went.
    pub rescans: usize,
    /// Pages are left: the run goes again.
    pub more: bool,
    /// The run ended early: the source moved on, or the tracker refused.
    pub ended: Option<RunEnd>,
}

/// Why a run stopped before it finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    SourceMoved,
    Tracker(SourceError),
    Unavailable,
    /// More changed since the watermark than one scan lists.
    TooManyChanges,
}

/// Told whenever a project's source or its sync state changes, so the
/// project's feed can say so.
pub trait SourceNotifier: Send + Sync {
    fn source_changed(&self, owner: &Owner, project: &ProjectId);
}

/// A notifier that tells nobody.
pub struct Quiet;

impl SourceNotifier for Quiet {
    fn source_changed(&self, _: &Owner, _: &ProjectId) {}
}

type Key = (Owner, ProjectId);

/// One project's runner. `reading` is set once the run has read the
/// source: a trigger before then joins that read, one after asks for one
/// more run.
#[derive(Debug, Default)]
struct Runner {
    reading: bool,
    again: bool,
}

/// Projects' issue sources and their runners.
pub struct IssueSources {
    issues: Arc<dyn IssueStore>,
    store: Arc<dyn SourceStore>,
    tracker: Option<Arc<dyn ExternalIssues>>,
    clock: Arc<dyn WallClock>,
    notifier: Arc<dyn SourceNotifier>,
    runners: Mutex<HashMap<Key, Runner>>,
    /// One turn per project being made: see [`Self::making`].
    making: Mutex<HashMap<Key, Arc<tokio::sync::Mutex<()>>>>,
    /// Off, a trigger starts no run: a test drives each run itself.
    autorun: std::sync::atomic::AtomicBool,
    me: Weak<IssueSources>,
}

/// The turn at making one project, from [`IssueSources::making`].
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
        // The map and this answer hold the only two: nobody waits for it.
        if Arc::strong_count(&self.turn) == 2 {
            making.remove(&self.key);
        }
    }
}

/// What applying one listed issue came to.
enum Applied {
    Done,
    /// Lost a race; the cursor must not pass it.
    Skipped,
    /// The source moved on: the run ends.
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

    /// Wait for, then hold, the one turn at making `project`: choosing its
    /// source and making its channel. Two creates under one request share
    /// the project id, so they take turns; the second then finds the
    /// first's channel, answers it as a retry, and leaves its source as
    /// that one made it, whichever source either asked for. Held until the
    /// answer is dropped.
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

    /// Whether a trigger starts a run. Off, runs happen only through
    /// [`Self::run_once`]; for tests that drive each run.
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

    /// The project's source and sync state.
    pub async fn view(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<SourceView, SourceRefused> {
        let row = self.store.source(owner.clone(), project.clone()).await?;
        Ok(SourceView::of(row, self.running(&(owner, project))))
    }

    /// Arm a pending source whose project exists now, and start its first
    /// sync. Anything else is left as it is.
    pub async fn arm(&self, owner: Owner, project: ProjectId) -> Result<SourceView, SourceRefused> {
        self.arm_as(owner, project, None).await
    }

    /// Arm the source of a project just made asking for `kind`: its pending
    /// one, or `kind` itself when a failed create under the same request
    /// removed that. The project made is what says it has a source.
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

    /// Whether the project's source is stored but its project not made yet.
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

    /// Take `project`'s issues from `repository`, or from Nessa when `None`,
    /// only while the stored source version is `expected` when given. A
    /// repository is resolved to its id first; a running sync finds its
    /// later writes refused.
    pub async fn set(
        &self,
        owner: Owner,
        project: ProjectId,
        repository: Option<GithubRepo>,
        expected: Option<u64>,
    ) -> Result<SourceView, SourceRefused> {
        let kind = match &repository {
            None => SourceKind::Nessa,
            Some(repository) => SourceKind::Github(self.resolve(repository).await?),
        };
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

    /// Store `repository` as the pending source of a project about to be
    /// made under `project`. The store decides, in one transaction, what
    /// stands: storing it again changes nothing, and neither does a source
    /// already armed there, since another `channel.create` under the same
    /// request made the project first and a retry keeps what it made.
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

    /// Remove the pending source of a project that was not made.
    pub async fn drop_pending(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<(), SourceRefused> {
        Ok(self.store.drop_pending(owner, project).await?)
    }

    /// Remove pending sources older than a day. Answers how many.
    pub async fn sweep_pending(&self) -> Result<usize, SourceRefused> {
        let before = self.clock.now_millis() - PENDING_FOR_MS;
        Ok(self.store.sweep_pending(before).await?)
    }

    /// Ask for a sync now. It answers at once; the end comes as a source
    /// change.
    pub async fn sync(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> Result<SourceView, SourceRefused> {
        let row = self.store.source(owner.clone(), project.clone()).await?;
        match row.as_ref().map(|row| (&row.kind, row.state)) {
            None | Some((SourceKind::Nessa, _)) => Err(SourceRefused::NotExternal),
            Some((_, SourceState::Pending)) => Err(SourceRefused::Pending),
            Some(_) => {
                self.trigger(owner.clone(), project.clone());
                Ok(SourceView::of(row, true))
            }
        }
    }

    /// Every armed GitHub source: what the timer and live events wake.
    pub async fn armed(&self) -> Result<Vec<(Owner, ProjectId, u64)>, SourceRefused> {
        Ok(self.store.armed_github().await?)
    }

    /// One minute of the timer, `minute` minutes after startup: wake each
    /// armed GitHub project whose turn it is, so every project syncs about
    /// every [`TIMER_MINUTES`], spread out, and once within the first
    /// [`FIRST_WITHIN_MINUTES`] after a restart; and once an hour, remove
    /// pending sources whose project was never made. Answers how many it woke.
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

    /// A live event says repository `repo_id` changed: sync every project
    /// that takes its issues from it. Only a wake; the run reads GitHub.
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

    /// Run the project's sync, or have the one running go once more.
    /// Triggers before a run has read the source join that run.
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

    /// One run: read what changed since the cursor and follow it, then
    /// sweep for deleted issues when that is due, then record how it ended,
    /// each at the source version read first.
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

/// One run of one project at source version `version`.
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

    /// The tracker refused: record it, keep the last good time.
    async fn end(&self, report: &mut SyncReport, error: SourceError) {
        report.ended = Some(RunEnd::Tracker(error));
        report.more = false;
        self.finish(report, error.into(), false).await;
    }

    /// Go on with the scan, or start one from the watermark, for up to
    /// [`PAGES_PER_RUN`] pages, applying each issue. The scan lists issues
    /// changed since its start time oldest created first, an order nothing
    /// moves, so its offset is a true position while nothing before it
    /// goes. Each page is checked for that: the entry just before it must
    /// still be the one listed last, or the scan starts over. Once it has
    /// listed everything the watermark moves to when it began, or to the
    /// earliest change it could not take. False when the run ended.
    async fn read(
        &self,
        tracker: &dyn ExternalIssues,
        row: &SourceRow,
        report: &mut SyncReport,
    ) -> bool {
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
                // A bulk import: nothing past here is reachable in one
                // scan. Start over next time rather than ask for a page
                // the tracker refuses.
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
            // Asked right after the page, so a gone entry that moved the
            // page back shows here.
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
                        // Lost a race: the next scan starts no later.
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
                // An entry before the page went, so the page may begin past
                // one never read. What was taken stands; list it all again.
                report.rescans += 1;
                scan.offset = 0;
                scan.last = None;
            } else {
                scan.offset = scan.offset.saturating_add(changed.listed);
                scan.last = changed.last.or(scan.last);
            }
            let (watermark, going_on) = if changed.full || moved {
                (row.watermark, Some(scan))
            } else {
                (Some(scan.watermark()), None)
            };
            let advanced = self.save(watermark, going_on, read).await;
            if !self.fenced(report, advanced) {
                return false;
            }
            // Its mirrors and how far the read is, to the feed now, not
            // only when the run ends.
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

    /// Follow one listed issue: open a mirror for an open one with none, or
    /// change the mirror only where GitHub changed since it last looked.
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
        // An older look than the one last taken changes nothing. One from
        // the same second may differ, since GitHub counts whole seconds: what
        // it says is compared with what was taken, below.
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
        // Nothing GitHub says differs from what was taken: nothing to write.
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

    /// Look for issues deleted on GitHub, a page of open mirrors at a time:
    /// read each by its own link, and on 404 or 410 read the repository;
    /// close the mirror as gone only while the repository still reads.
    /// Also takes the repository's current name. False when the run ended.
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
                // Found: followed as a listed look would be, so a change
                // the listing missed is still taken.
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
            // Missing may mean deleted, or that access to the repository
            // went a moment ago: only a repository that still reads says
            // the issue is gone.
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
        // A short page went round to the end: start from the first again.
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

/// Two changes of one issue as one: `second` was made on `first`'s issue,
/// so it is stored one version past where `first` started.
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
