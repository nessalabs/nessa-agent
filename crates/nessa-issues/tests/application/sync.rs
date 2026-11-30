//! The sync against a scripted GitHub and the real store. Each test forces
//! one rule of `IssueSourceSync.tla` or `IssueMirrorFollow.tla` on the code.
use super::*;
use crate::application::{
    ChangedPage, CreateIssue, IssueError, IssueFilter, IssueRef, IssuesService, PersonChange,
    RepoIdentity, SourceFuture,
};
use crate::domain::{CommentBody, Description, Intent, ThreadId, Title};
use crate::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use tokio::sync::{oneshot, Notify};

struct Clock(AtomicI64);

impl WallClock for Clock {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

impl Clock {
    fn pass(&self, millis: i64) {
        self.0.fetch_add(millis, Ordering::SeqCst);
    }
}

#[derive(Clone)]
struct GhIssue {
    title: String,
    body: String,
    state: OutsideState,
    updated_at: i64,
    /// GitHub lists pull requests among the issues.
    pull: bool,
}

/// One repository on a scripted GitHub. `per_page` issues make a full page.
struct Github {
    id: u64,
    name: Mutex<GithubRepo>,
    issues: Mutex<BTreeMap<u64, GhIssue>>,
    readable: Mutex<bool>,
    rate_limited: Mutex<bool>,
    per_page: usize,
    changed_calls: AtomicUsize,
    /// When set, the next `changed` read waits here: the test is told it
    /// began, and lets it go on.
    hold: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
    clock: AtomicI64,
    /// An issue changed on GitHub right after the next page is answered.
    touch_after_page: Mutex<Option<u64>>,
    delete_after_page: Mutex<Option<u64>>,
}

impl Github {
    fn new(id: u64, name: &str) -> Arc<Self> {
        Arc::new(Self {
            id,
            name: Mutex::new(GithubRepo::parse(name).unwrap()),
            issues: Mutex::new(BTreeMap::new()),
            readable: Mutex::new(true),
            rate_limited: Mutex::new(false),
            per_page: 50,
            changed_calls: AtomicUsize::new(0),
            hold: Mutex::new(None),
            clock: AtomicI64::new(1_700_000_000),
            touch_after_page: Mutex::new(None),
            delete_after_page: Mutex::new(None),
        })
    }

    /// GitHub's clock moves on a second per change.
    fn tick(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn open(&self, number: u64, title: &str) {
        let updated_at = self.tick();
        self.issues.lock().unwrap().insert(
            number,
            GhIssue {
                title: title.to_owned(),
                body: format!("body {number}"),
                state: OutsideState::Open,
                updated_at,
                pull: false,
            },
        );
    }

    fn pull_request(&self, number: u64) {
        self.open(number, &format!("Pull {number}"));
        self.issues.lock().unwrap().get_mut(&number).unwrap().pull = true;
    }

    fn change(&self, number: u64, change: impl FnOnce(&mut GhIssue)) {
        let updated_at = self.tick();
        let mut issues = self.issues.lock().unwrap();
        let issue = issues.get_mut(&number).unwrap();
        change(issue);
        issue.updated_at = updated_at;
    }

    fn delete(&self, number: u64) {
        self.issues.lock().unwrap().remove(&number);
    }

    /// The next `changed` read waits: answers when it began, and a sender
    /// that lets it go on.
    fn hold_next(&self) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (began, began_rx) = oneshot::channel();
        let (release, release_rx) = oneshot::channel();
        *self.hold.lock().unwrap() = Some((began, release_rx));
        (began_rx, release)
    }

    fn check(&self) -> Result<(), SourceError> {
        if *self.rate_limited.lock().unwrap() {
            return Err(SourceError::RateLimited);
        }
        if !*self.readable.lock().unwrap() {
            return Err(SourceError::NotFound);
        }
        Ok(())
    }

    /// What a listing from `since` holds now, oldest created first: on
    /// this GitHub, by number.
    fn listing(&self, since: Option<i64>) -> Vec<(u64, GhIssue)> {
        self.issues
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, issue)| since.is_none_or(|since| issue.updated_at >= since))
            .map(|(number, issue)| (*number, issue.clone()))
            .collect()
    }

    fn identity(&self) -> RepoIdentity {
        RepoIdentity {
            id: self.id,
            name: self.name.lock().unwrap().clone(),
        }
    }
}

impl ExternalIssues for Github {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
        let answer = self.check().and_then(|()| {
            if *name == *self.name.lock().unwrap() {
                Ok(self.identity())
            } else {
                Err(SourceError::NotFound)
            }
        });
        Box::pin(async move { answer })
    }

    fn repository(&self, id: u64) -> SourceFuture<'_, RepoIdentity> {
        let answer = self.check().and_then(|()| {
            if id == self.id {
                Ok(self.identity())
            } else {
                Err(SourceError::NotFound)
            }
        });
        Box::pin(async move { answer })
    }

    fn changed(&self, id: u64, since: Option<i64>, offset: u32) -> SourceFuture<'_, ChangedPage> {
        self.changed_calls.fetch_add(1, Ordering::SeqCst);
        let hold = self.hold.lock().unwrap().take();
        Box::pin(async move {
            if let Some((began, release)) = hold {
                let _ = began.send(());
                let _ = release.await;
            }
            self.check()?;
            assert_eq!(id, self.id);
            let listed: Vec<(u64, GhIssue)> = self
                .listing(since)
                .into_iter()
                .skip(offset as usize)
                .take(self.per_page)
                .collect();
            let full = listed.len() == self.per_page;
            let count = u32::try_from(listed.len()).unwrap();
            let last = listed.last().map(|(number, _)| *number);
            let issues: Vec<OutsideIssue> = listed
                .into_iter()
                .filter(|(_, issue)| !issue.pull)
                .map(|(number, issue)| outside(number, issue))
                .collect();
            if let Some(number) = self.touch_after_page.lock().unwrap().take() {
                self.change(number, |issue| issue.title.push_str(" (edited)"));
            }
            if let Some(number) = self.delete_after_page.lock().unwrap().take() {
                self.delete(number);
            }
            Ok(ChangedPage {
                issues,
                listed: count,
                last,
                full,
            })
        })
    }

    fn number_before(
        &self,
        id: u64,
        since: Option<i64>,
        offset: u32,
    ) -> SourceFuture<'_, Option<u64>> {
        let answer = self.check().map(|()| {
            assert_eq!(id, self.id);
            let index = (offset as usize).checked_sub(1)?;
            self.listing(since).get(index).map(|(number, _)| *number)
        });
        Box::pin(async move { answer })
    }

    fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look> {
        let answer = (|| {
            if *self.rate_limited.lock().unwrap() {
                return Err(SourceError::RateLimited);
            }
            if id != self.id || !*self.readable.lock().unwrap() {
                return Ok(Look::Missing);
            }
            Ok(match self.issues.lock().unwrap().get(&number) {
                Some(issue) => Look::Found(outside(number, issue.clone())),
                None => Look::Missing,
            })
        })();
        Box::pin(async move { answer })
    }
}

fn outside(number: u64, issue: GhIssue) -> OutsideIssue {
    OutsideIssue {
        number,
        title: issue.title,
        body: issue.body,
        state: issue.state,
        updated_at: issue.updated_at,
        url: format!("https://github.com/x/y/issues/{number}"),
    }
}

/// Several repositories behind one sign-in.
struct Hub(Vec<Arc<Github>>);

impl Hub {
    fn by_id(&self, id: u64) -> Option<&Arc<Github>> {
        self.0.iter().find(|github| github.id == id)
    }
}

impl ExternalIssues for Hub {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
        match self.0.iter().find(|g| *g.name.lock().unwrap() == *name) {
            Some(github) => github.resolve(name),
            None => Box::pin(async { Err(SourceError::NotFound) }),
        }
    }
    fn repository(&self, id: u64) -> SourceFuture<'_, RepoIdentity> {
        match self.by_id(id) {
            Some(github) => github.repository(id),
            None => Box::pin(async { Err(SourceError::NotFound) }),
        }
    }
    fn changed(&self, id: u64, since: Option<i64>, offset: u32) -> SourceFuture<'_, ChangedPage> {
        self.by_id(id).unwrap().changed(id, since, offset)
    }
    fn number_before(
        &self,
        id: u64,
        since: Option<i64>,
        offset: u32,
    ) -> SourceFuture<'_, Option<u64>> {
        self.by_id(id).unwrap().number_before(id, since, offset)
    }
    fn issue(&self, id: u64, number: u64) -> SourceFuture<'_, Look> {
        match self.by_id(id) {
            Some(github) => github.issue(id, number),
            None => Box::pin(async { Ok(Look::Missing) }),
        }
    }
}

/// Counts the notices the feed would be told.
#[derive(Default)]
struct Told(AtomicUsize, Notify);

impl SourceNotifier for Told {
    fn source_changed(&self, _: &Owner, _: &ProjectId) {
        self.0.fetch_add(1, Ordering::SeqCst);
        self.1.notify_waiters();
    }
}

struct World {
    _directory: tempfile::TempDir,
    service: IssuesService,
    sources: Arc<IssueSources>,
    store: Arc<LocalIssueStore>,
    clock: Arc<Clock>,
    a: Arc<Github>,
    b: Arc<Github>,
    told: Arc<Told>,
}

fn world() -> World {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
    let clock = Arc::new(Clock(AtomicI64::new(1_000_000)));
    let a = Github::new(101, "nessalabs/alpha");
    let b = Github::new(202, "nessalabs/beta");
    let told = Arc::new(Told::default());
    let sources = IssueSources::new(
        store.clone(),
        store.clone(),
        Some(Arc::new(Hub(vec![a.clone(), b.clone()]))),
        clock.clone(),
        told.clone(),
    );
    let service = IssuesService::new(
        store.clone(),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        clock.clone(),
    )
    .with_sources(sources.clone());
    // Each test drives its runs, but the one about triggers.
    sources.set_autorun(false);
    World {
        _directory: directory,
        service,
        sources,
        store,
        clock,
        a,
        b,
        told,
    }
}

fn owner_named(name: &str) -> Owner {
    Owner::new(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new(name).unwrap(),
    )
}

fn owner() -> Owner {
    owner_named("p")
}

fn person() -> Actor {
    Actor::Person(PrincipalId::new("p").unwrap())
}

fn project() -> ProjectId {
    ProjectId::new("ch_tracked").unwrap()
}

fn repo(name: &str) -> GithubRepo {
    GithubRepo::parse(name).unwrap()
}

impl World {
    async fn track(&self, name: &str) -> SourceView {
        self.sources
            .set(owner(), project(), Some(repo(name)), None)
            .await
            .unwrap()
    }

    async fn run(&self) -> SyncReport {
        self.sources.run_once(owner(), project()).await
    }

    async fn all(&self) -> Vec<Issue> {
        self.service
            .list(
                owner(),
                IssueFilter {
                    project: Some(project()),
                    include_closed: true,
                    ..IssueFilter::default()
                },
                None,
            )
            .await
            .unwrap()
            .issues
    }

    async fn mirror(&self, number: u64) -> Issue {
        let link = self
            .store
            .mirror(owner(), project(), self.a.id, number)
            .await
            .unwrap()
            .expect("a mirror");
        self.store.read(owner(), link.issue).await.unwrap().unwrap()
    }

    async fn row(&self) -> SourceRow {
        self.store
            .source(owner(), project())
            .await
            .unwrap()
            .unwrap()
    }

    async fn person_move(&self, issue: &Issue, to: PersonMove) -> Issue {
        self.service
            .person_change(
                owner(),
                person(),
                IssueRef::Id(issue.id.clone()),
                issue.version,
                PersonChange::Move(to),
            )
            .await
            .unwrap()
    }
}

/// Wait until the project's runner has stopped.
async fn settled(world: &World) {
    for _ in 0..200 {
        if world.sources.view(owner(), project()).await.unwrap().runner != RunnerState::Syncing {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panic!("the runner never stopped");
}

#[tokio::test]
async fn open_issues_are_mirrored_once_and_a_second_read_changes_nothing() {
    let world = world();
    world.a.open(1, "Fix export");
    world.a.open(2, "Pin host\u{7}");
    world
        .a
        .change(2, |issue| issue.state = OutsideState::Closed);
    world.a.open(3, "Ship it");
    world.track("nessalabs/alpha").await;
    let first = world.run().await;
    assert_eq!((first.created, first.ended), (2, None), "{first:?}");
    let mirror = world.mirror(1).await;
    assert_eq!(mirror.created_by, Actor::Tracker(ExternalSource::Github));
    assert_eq!(mirror.status, Status::Todo);
    assert_eq!(mirror.description.as_str(), "body 1");
    let row = world.row().await;
    assert_eq!(row.outcome, Some(SyncOutcome::Complete));
    assert!(row.synced_at.is_some());
    let versions: Vec<_> = world.all().await.iter().map(|i| i.version).collect();
    let again = world.run().await;
    assert_eq!(again, SyncReport::default());
    let after: Vec<_> = world.all().await.iter().map(|i| i.version).collect();
    assert_eq!(versions, after, "an unchanged read moves no version");
    assert_eq!(world.all().await.len(), 2);
}

#[tokio::test]
async fn a_done_mirror_stays_done_until_github_itself_closes_and_reopens_it() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    // The lead finishes: Done while GitHub is still open.
    let done = world
        .person_move(&world.mirror(1).await, PersonMove::Close)
        .await;
    assert_eq!(done.status, Status::Done);
    // GitHub edits the body: the text follows, the status stays.
    world
        .a
        .change(1, |issue| issue.body = "steps to reproduce".into());
    let edited = world.run().await;
    assert_eq!((edited.bodies_taken, edited.reopened), (1, 0));
    let still = world.mirror(1).await;
    assert_eq!(still.status, Status::Done);
    assert_eq!(still.description.as_str(), "steps to reproduce");
    // GitHub closes it (already Done here), then reopens: back to Todo.
    world
        .a
        .change(1, |issue| issue.state = OutsideState::Closed);
    assert_eq!(world.run().await.closed, 0);
    world.a.change(1, |issue| issue.state = OutsideState::Open);
    assert_eq!(world.run().await.reopened, 1);
    assert_eq!(world.mirror(1).await.status, Status::Todo);
    // A person reopening a mirror GitHub closed stands until GitHub moves.
    world
        .a
        .change(1, |issue| issue.state = OutsideState::NotPlanned);
    assert_eq!(world.run().await.canceled, 1);
    let canceled = world.mirror(1).await;
    assert_eq!(canceled.status, Status::Canceled);
    world.person_move(&canceled, PersonMove::Reopen).await;
    world
        .a
        .change(1, |issue| issue.title = "Fix export on Safari".into());
    let renamed = world.run().await;
    assert_eq!(
        (renamed.renamed, renamed.closed, renamed.canceled),
        (1, 0, 0)
    );
    let mirror = world.mirror(1).await;
    assert_eq!(mirror.status, Status::Todo);
    assert_eq!(mirror.title.as_str(), "Fix export on Safari");
}

#[tokio::test]
async fn a_missing_issue_closes_its_mirror_only_while_the_repository_reads() {
    let world = world();
    world.a.open(1, "Fix export");
    world.a.open(2, "Pin host");
    world.track("nessalabs/alpha").await;
    world.run().await;
    // Access goes between the read and the sweep: the sweep's reads 404.
    world.a.delete(2);
    *world.a.readable.lock().unwrap() = false;
    world.clock.pass(SWEEP_EVERY_MS);
    let lost = world.run().await;
    assert_eq!(lost.gone, 0);
    assert!(world.all().await.iter().all(|i| !i.status.is_closed()));
    // Access back, the sweep due again: only the deleted one goes.
    *world.a.readable.lock().unwrap() = true;
    world.clock.pass(SWEEP_EVERY_MS);
    let swept = world.run().await;
    assert_eq!(swept.gone, 1, "{swept:?}");
    let gone = world.mirror(2).await;
    assert_eq!(gone.status, Status::Canceled);
    assert_eq!(world.mirror(1).await.status, Status::Todo);
    // Reopened by the person after that, it is never swept again.
    world.person_move(&gone, PersonMove::Reopen).await;
    world.clock.pass(SWEEP_EVERY_MS);
    assert_eq!(world.run().await.gone, 0);
    assert_eq!(world.mirror(2).await.status, Status::Todo);
}

#[tokio::test]
async fn a_renamed_repository_keeps_one_mirror_per_issue() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    *world.a.name.lock().unwrap() = repo("nessalabs/alpha-renamed");
    world.a.change(1, |issue| issue.body = "moved".into());
    world.clock.pass(SWEEP_EVERY_MS);
    let report = world.run().await;
    assert_eq!((report.created, report.bodies_taken), (0, 1));
    assert_eq!(world.all().await.len(), 1);
    match world.row().await.kind {
        SourceKind::Github(github) => {
            assert_eq!(github.repo_id, 101);
            assert_eq!(github.name.to_string(), "nessalabs/alpha-renamed");
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_change_during_a_read_is_taken_next_run_and_a_second_is_never_applied_twice() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    // GitHub changes it after the read listed it: the next read lists it.
    world
        .a
        .change(1, |issue| issue.title = "Fix export on Safari".into());
    // Another issue changed in that very second.
    let cursor = world.a.issues.lock().unwrap()[&1].updated_at;
    world.a.issues.lock().unwrap().insert(
        2,
        GhIssue {
            title: "Same second".into(),
            body: String::new(),
            state: OutsideState::Open,
            updated_at: cursor,
            pull: false,
        },
    );
    let next = world.run().await;
    assert_eq!((next.renamed, next.created), (1, 1), "{next:?}");
    // What was taken is listed again, and nothing is applied twice.
    let versions: Vec<_> = world.all().await.iter().map(|i| i.version).collect();
    assert_eq!(world.run().await, SyncReport::default());
    let after: Vec<_> = world.all().await.iter().map(|i| i.version).collect();
    assert_eq!(versions, after);
}

#[tokio::test]
async fn a_run_whose_source_moved_on_mid_read_keeps_nothing() {
    for back_to_a in [false, true] {
        let world = world();
        world.a.open(1, "Fix export");
        world.b.open(1, "Another repository");
        world.track("nessalabs/alpha").await;
        let (began, release) = world.a.hold_next();
        let running = {
            let sources = world.sources.clone();
            tokio::spawn(async move { sources.run_once(owner(), project()).await })
        };
        began.await.unwrap();
        if back_to_a {
            // A, then Nessa, then A again: a new setting the old read
            // knows nothing about, under the same repository.
            world
                .sources
                .set(owner(), project(), None, None)
                .await
                .unwrap();
            world.track("nessalabs/alpha").await;
        } else {
            world.track("nessalabs/beta").await;
        }
        release.send(()).unwrap();
        let report = running.await.unwrap();
        assert_eq!(report.ended, Some(RunEnd::SourceMoved), "{report:?}");
        assert!(world.all().await.is_empty(), "no mirror from the old run");
        let row = world.row().await;
        assert_eq!((row.watermark, row.scan), (None, None));
        assert_eq!(row.synced_at, None);
        assert_eq!(row.outcome, None);
        assert_eq!(row.version, if back_to_a { 3 } else { 2 });
    }
}

#[tokio::test]
async fn triggers_during_a_run_make_exactly_one_more_run() {
    let world = world();
    world.sources.set_autorun(true);
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    settled(&world).await;
    let before = world.a.changed_calls.load(Ordering::SeqCst);
    let (began, release) = world.a.hold_next();
    world.sources.trigger(owner(), project());
    began.await.unwrap();
    for _ in 0..10 {
        world.sources.trigger(owner(), project());
    }
    assert_eq!(
        world.sources.view(owner(), project()).await.unwrap().runner,
        RunnerState::Syncing
    );
    release.send(()).unwrap();
    settled(&world).await;
    assert_eq!(world.a.changed_calls.load(Ordering::SeqCst) - before, 2);
    assert!(world.told.0.load(Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn a_github_project_opens_no_top_level_issue_of_its_own_pending_included() {
    let world = world();
    let create = || CreateIssue {
        project: project(),
        title: Title::new("My own").unwrap(),
        description: Description::default(),
        priority: Priority::None,
        labels: Labels::default(),
        parent: None,
        external: Vec::new(),
        lead: None,
    };
    world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    assert_eq!(
        world
            .service
            .create(owner(), person(), create())
            .await
            .err(),
        Some(IssueError::SourcedElsewhere)
    );
    // Pending: nothing syncs it.
    assert_eq!(
        world.sources.sync(owner(), project()).await,
        Err(SourceRefused::Pending)
    );
    assert_eq!(world.run().await, SyncReport::default());
    world.sources.arm(owner(), project()).await.unwrap();
    assert_eq!(
        world
            .service
            .create(owner(), person(), create())
            .await
            .err(),
        Some(IssueError::SourcedElsewhere)
    );
    world
        .sources
        .set(owner(), project(), None, None)
        .await
        .unwrap();
    assert!(world
        .service
        .create(owner(), person(), create())
        .await
        .is_ok());
    assert_eq!(
        world.sources.sync(owner(), project()).await,
        Err(SourceRefused::NotExternal)
    );
}

#[tokio::test]
async fn a_source_change_names_the_version_it_was_decided_on() {
    let world = world();
    let set = world.track("nessalabs/alpha").await;
    let version = set.row.unwrap().version;
    assert_eq!(
        world
            .sources
            .set(owner(), project(), None, Some(version + 1))
            .await,
        Err(SourceRefused::Stale)
    );
    // The setting in force again changes nothing, not even the version.
    let same = world
        .sources
        .set(
            owner(),
            project(),
            Some(repo("nessalabs/alpha")),
            Some(version),
        )
        .await
        .unwrap();
    assert_eq!(same.row.unwrap().version, version);
    assert_eq!(
        world
            .sources
            .set(owner(), project(), Some(repo("nessalabs/nowhere")), None)
            .await,
        Err(SourceRefused::Source(SourceError::NotFound))
    );
}

#[tokio::test]
async fn a_pending_source_is_removed_when_its_project_is_never_made() {
    let world = world();
    world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    world
        .sources
        .drop_pending(owner(), project())
        .await
        .unwrap();
    assert!(world
        .store
        .source(owner(), project())
        .await
        .unwrap()
        .is_none());
    world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    assert_eq!(world.sources.sweep_pending().await.unwrap(), 0);
    world.clock.pass(PENDING_FOR_MS + 1);
    assert_eq!(world.sources.sweep_pending().await.unwrap(), 1);
    // An armed one is never swept.
    world.track("nessalabs/alpha").await;
    world.clock.pass(PENDING_FOR_MS + 1);
    assert_eq!(world.sources.sweep_pending().await.unwrap(), 0);
}

#[tokio::test]
async fn a_made_project_keeps_its_source_when_a_refused_create_dropped_it() {
    let world = world();
    // Two creates under one request both keep alpha pending; one is refused
    // and drops the row before the other, which made the project, arms it.
    let pending = world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    world
        .sources
        .drop_pending(owner(), project())
        .await
        .unwrap();
    let armed = world
        .sources
        .arm_made(owner(), project(), pending.kind.clone())
        .await
        .unwrap();
    assert_eq!(
        (armed.kind, armed.state),
        (pending.kind, SourceState::Armed)
    );
    // Once armed, a refused create's drop leaves it be.
    world
        .sources
        .drop_pending(owner(), project())
        .await
        .unwrap();
    assert_eq!(world.row().await.state, SourceState::Armed);
}

#[tokio::test]
async fn a_made_project_arms_what_it_asked_for_not_what_a_refused_create_put() {
    let world = world();
    // The create that makes the project asked for alpha; a refused one under
    // the same request put beta pending meanwhile.
    let asked = world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/beta"))
        .await
        .unwrap();
    let armed = world
        .sources
        .arm_made(owner(), project(), asked.kind.clone())
        .await
        .unwrap();
    assert_eq!((armed.kind, armed.state), (asked.kind, SourceState::Armed));
}

#[tokio::test]
async fn creates_of_one_project_take_turns_and_the_turn_is_let_go() {
    let world = world();
    let first = world.sources.making(owner(), project()).await;
    let sources = world.sources.clone();
    let second = tokio::spawn(async move { sources.making(owner(), project()).await });
    tokio::task::yield_now().await;
    assert!(!second.is_finished(), "the second waits for the first");
    // Another project is not held up.
    drop(
        world
            .sources
            .making(owner(), ProjectId::new("ch_other").unwrap())
            .await,
    );
    drop(first);
    drop(second.await.unwrap());
    // Once nobody holds it, the turn is gone, and taken again at once.
    drop(world.sources.making(owner(), project()).await);
}

#[tokio::test]
async fn a_late_create_under_the_same_request_keeps_the_source_another_armed() {
    let world = world();
    // Two creates under one request: the second made the project with beta.
    let first = world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/beta"))
        .await
        .unwrap();
    world.sources.arm(owner(), project()).await.unwrap();
    // The first one's write lands only now, and changes nothing.
    let late = world
        .sources
        .put_pending(owner(), project(), &repo("nessalabs/alpha"))
        .await
        .unwrap();
    let row = world.row().await;
    assert_eq!(row.state, SourceState::Armed);
    assert!(matches!(&row.kind, SourceKind::Github(github) if github.repo_id == world.b.id));
    assert_eq!(late.row, Some(row));
    assert_ne!(first.row.unwrap().version, 0);
}

#[tokio::test]
async fn an_issue_changed_between_two_pages_shifts_none_past_the_read() {
    let world = world();
    for number in 1..=100 {
        world.a.open(number, &format!("Issue {number}"));
    }
    world.track("nessalabs/alpha").await;
    // Issue 1 moves to the end of the listing once page one is answered: by
    // offset, page two would start at issue 52 and never list 51.
    *world.a.touch_after_page.lock().unwrap() = Some(1);
    world.run().await;
    for number in [50, 51, 52, 100] {
        assert_eq!(
            world.mirror(number).await.title.as_str(),
            format!("Issue {number}")
        );
    }
    assert_eq!(world.mirror(1).await.title.as_str(), "Issue 1 (edited)");
}

#[tokio::test]
async fn an_issue_deleted_before_the_next_page_starts_the_scan_over() {
    let world = world();
    for number in 1..=120 {
        world.a.open(number, &format!("Issue {number}"));
    }
    world.track("nessalabs/alpha").await;
    // Issue 1 goes once page one is answered: every later entry moves one
    // place back, so page two at offset 50 would begin at 52 and 51, never
    // read, would be left behind once the watermark moved on.
    *world.a.delete_after_page.lock().unwrap() = Some(1);
    let report = world.run().await;
    assert_eq!(report.rescans, 1, "{report:?}");
    for number in [50, 51, 52, 120] {
        assert_eq!(
            world.mirror(number).await.title.as_str(),
            format!("Issue {number}")
        );
    }
    assert_eq!(world.row().await.outcome, Some(SyncOutcome::Complete));
}

#[tokio::test]
async fn a_scan_left_mid_way_keeps_its_last_entry_for_the_next_run() {
    let world = world();
    for number in 1..=520 {
        world.a.open(number, &format!("Issue {number}"));
    }
    world.track("nessalabs/alpha").await;
    world.run().await;
    let scan = world.row().await.scan.unwrap();
    assert_eq!((scan.offset, scan.last), (500, Some(500)));
    // Gone between two runs: the next run sees it and lists again.
    world.a.delete(3);
    let second = world.run().await;
    assert_eq!(second.rescans, 1, "{second:?}");
    for _ in 0..3 {
        if !world.run().await.more {
            break;
        }
    }
    assert_eq!(world.row().await.outcome, Some(SyncOutcome::Complete));
    assert_eq!(world.mirror(501).await.title.as_str(), "Issue 501");
}

#[tokio::test]
async fn a_big_repository_pages_over_several_runs_and_saves_its_place() {
    let world = world();
    for number in 1..=520 {
        world.a.open(number, &format!("Issue {number}"));
    }
    world.track("nessalabs/alpha").await;
    let first = world.run().await;
    assert_eq!((first.created, first.more), (500, true));
    let row = world.row().await;
    assert_eq!(
        (row.outcome, row.read, row.synced_at),
        (Some(SyncOutcome::Paging), 500, None)
    );
    let second = world.run().await;
    assert_eq!((second.created, second.more), (20, false), "{second:?}");
    assert_eq!(world.row().await.outcome, Some(SyncOutcome::Complete));
    for number in [1, 500, 501, 520] {
        assert_eq!(
            world.mirror(number).await.title.as_str(),
            format!("Issue {number}")
        );
    }
}

#[tokio::test]
async fn pages_of_only_pull_requests_still_move_the_read_on() {
    let world = world();
    for number in 1..=520 {
        world.a.pull_request(number);
    }
    world.a.open(521, "Behind the pull requests");
    world.track("nessalabs/alpha").await;
    let first = world.run().await;
    assert_eq!((first.created, first.more), (0, true), "{first:?}");
    assert_eq!(
        world.row().await.scan.map(|scan| scan.offset),
        Some(500),
        "the scan counts the pull requests it listed"
    );
    let second = world.run().await;
    assert_eq!((second.created, second.more), (1, false), "{second:?}");
    assert_eq!(
        world.mirror(521).await.title.as_str(),
        "Behind the pull requests"
    );
}

#[tokio::test]
async fn full_pages_all_in_one_second_are_read_past_on_the_next_run() {
    let world = world();
    // 520 changes in the very same second, then one later.
    let second = world.a.tick();
    for number in 1..=520 {
        world.a.open(number, &format!("Issue {number}"));
        world
            .a
            .issues
            .lock()
            .unwrap()
            .get_mut(&number)
            .unwrap()
            .updated_at = second;
    }
    world.a.open(521, "After them");
    world.track("nessalabs/alpha").await;
    // Listed oldest created first, an order a shared second does not move.
    let first = world.run().await;
    assert_eq!((first.created, first.more), (500, true), "{first:?}");
    assert_eq!(world.row().await.scan.map(|scan| scan.offset), Some(500));
    let next = world.run().await;
    assert_eq!((next.created, next.more), (21, false), "{next:?}");
    let row = world.row().await;
    assert_eq!(row.scan, None, "the scan listed everything");
    assert!(row.watermark.is_some());
    assert_eq!(world.mirror(521).await.title.as_str(), "After them");
}

#[tokio::test]
async fn a_close_in_the_same_second_as_the_last_look_is_still_followed() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    // GitHub closes it and edits it in the very second already taken.
    {
        let mut issues = world.a.issues.lock().unwrap();
        let issue = issues.get_mut(&1).unwrap();
        issue.state = OutsideState::Closed;
        issue.title = "Fix export now".into();
    }
    let report = world.run().await;
    assert_eq!((report.closed, report.renamed), (1, 1), "{report:?}");
    let mirror = world.mirror(1).await;
    assert!(mirror.status.is_closed());
    assert_eq!(mirror.title.as_str(), "Fix export now");
    // Listed again unchanged, it writes nothing.
    assert_eq!(world.run().await, SyncReport::default());
    assert_eq!(world.mirror(1).await.version, mirror.version);
}

#[tokio::test]
async fn an_edit_is_followed_while_github_runs_minutes_behind_this_clock() {
    let world = world();
    // This clock is four minutes ahead of GitHub's: the watermark comes
    // from this clock less SCAN_MARGIN_SECONDS, so it still sits before
    // GitHub's own stamp on the next edit.
    let github_now = world.a.clock.load(Ordering::SeqCst);
    world
        .clock
        .0
        .store((github_now + 240) * 1000, Ordering::SeqCst);
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    assert!(world.row().await.watermark.unwrap() <= github_now);
    world.a.change(1, |issue| {
        issue.title = "Fix export now".into();
        issue.state = OutsideState::Closed;
    });
    let report = world.run().await;
    assert_eq!((report.closed, report.renamed), (1, 1), "{report:?}");
}

#[tokio::test]
async fn a_rate_limit_keeps_the_issues_and_the_last_good_time() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    let synced = world.row().await.synced_at;
    *world.a.rate_limited.lock().unwrap() = true;
    world
        .a
        .change(1, |issue| issue.state = OutsideState::Closed);
    let limited = world.run().await;
    assert_eq!(
        limited.ended,
        Some(RunEnd::Tracker(SourceError::RateLimited))
    );
    let row = world.row().await;
    assert_eq!(row.outcome, Some(SyncOutcome::RateLimited));
    assert_eq!(row.synced_at, synced);
    assert_eq!(world.mirror(1).await.status, Status::Todo);
}

#[tokio::test]
async fn a_long_github_body_is_cleaned_and_cut_and_an_unchanged_one_moves_nothing() {
    let world = world();
    world.a.open(1, "Fix export");
    world.a.change(1, |issue| {
        issue.body = format!("line\r\n{}", "y".repeat(40 * 1024));
    });
    world.track("nessalabs/alpha").await;
    world.run().await;
    let mirror = world.mirror(1).await;
    assert!(mirror.description.as_str().starts_with("line\ny"));
    assert!(mirror.description.as_str().len() <= Description::MAX_BYTES);
    assert!(mirror
        .description
        .as_str()
        .ends_with("https://github.com/x/y/issues/1"));
    // Only the title moved: the cut body is left as it was.
    world
        .a
        .change(1, |issue| issue.title = "Fix export now".into());
    let report = world.run().await;
    assert_eq!((report.renamed, report.bodies_taken), (1, 0));
    assert_eq!(world.mirror(1).await.version, mirror.version + 1);
    assert_eq!(mirror.description_source_bytes, Some(6 + 40 * 1024));
    // A body edited on GitHub carries its own size before the cut, both ways.
    world.a.change(1, |issue| issue.body = "short now".into());
    assert_eq!(world.run().await.bodies_taken, 1);
    assert_eq!(world.mirror(1).await.description_source_bytes, None);
    world
        .a
        .change(1, |issue| issue.body = "z".repeat(20 * 1024));
    assert_eq!(world.run().await.bodies_taken, 1);
    assert_eq!(
        world.mirror(1).await.description_source_bytes,
        Some(20 * 1024)
    );
}

#[tokio::test]
async fn one_owners_default_project_never_joins_anothers() {
    let world = world();
    world.a.open(1, "Fix export");
    let default = ProjectId::new("default").unwrap();
    world
        .sources
        .set(
            owner_named("x"),
            default.clone(),
            Some(repo("nessalabs/alpha")),
            None,
        )
        .await
        .unwrap();
    world
        .sources
        .run_once(owner_named("x"), default.clone())
        .await;
    assert!(world
        .store
        .mirror(owner_named("y"), default.clone(), 101, 1)
        .await
        .unwrap()
        .is_none());
    assert!(world
        .store
        .source(owner_named("y"), default.clone())
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        world.sources.run_once(owner_named("y"), default).await,
        SyncReport::default()
    );
}

#[tokio::test]
async fn a_mirrors_own_link_stays_and_the_lead_splits_under_it() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    let mirror = world.mirror(1).await;
    assert_eq!(
        world
            .service
            .person_change(
                owner(),
                person(),
                IssueRef::Id(mirror.id.clone()),
                mirror.version,
                PersonChange::Unlink(mirror.external[0].clone()),
            )
            .await
            .err(),
        Some(IssueError::Refused(
            crate::domain::IssueRefusal::MirrorField
        ))
    );
    let led = world
        .service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(mirror.id.clone()),
            mirror.version,
            PersonChange::HandTo(ThreadId::new("lead").unwrap()),
        )
        .await
        .unwrap();
    let child = world
        .service
        .thread_split(
            ThreadId::new("lead").unwrap(),
            IssueRef::Id(mirror.id.clone()),
            led.version,
            Title::new("Only on Safari").unwrap(),
            Description::default(),
            Priority::None,
        )
        .await
        .unwrap();
    assert_eq!(child.parent, Some(mirror.id.clone()));
    // Comments and the work stay Nessa's: a sync leaves them be.
    world
        .service
        .comment(
            owner(),
            person(),
            IssueRef::Id(mirror.id.clone()),
            CommentBody::new("on it").unwrap(),
            Intent::Note,
            "desktop".to_owned(),
        )
        .await
        .unwrap();
    world
        .a
        .change(1, |issue| issue.title = "Fix export (Safari)".into());
    world.run().await;
    let followed = world.mirror(1).await;
    assert_eq!(followed.status, Status::Working);
    assert_eq!(
        followed.lead.map(|lead| lead.thread),
        Some(ThreadId::new("lead").unwrap())
    );
}

#[test]
fn the_timer_wakes_each_project_once_a_period_and_soon_after_a_restart() {
    for name in ["a", "b", "c", "default", "ch_x"] {
        let project = ProjectId::new(name).unwrap();
        let first = (0..FIRST_WITHIN_MINUTES)
            .filter(|minute| due(&owner(), &project, *minute))
            .count();
        assert_eq!(first, 1, "{name}");
        let period = (FIRST_WITHIN_MINUTES..FIRST_WITHIN_MINUTES + TIMER_MINUTES)
            .filter(|minute| due(&owner(), &project, *minute))
            .count();
        assert_eq!(period, 1, "{name}");
    }
}

fn own_issue(external: Vec<crate::domain::ExternalIssue>) -> CreateIssue {
    CreateIssue {
        project: project(),
        title: Title::new("My own").unwrap(),
        description: Description::default(),
        priority: Priority::None,
        labels: Labels::default(),
        parent: None,
        external,
        lead: None,
    }
}

#[tokio::test]
async fn a_persons_link_to_the_tracked_repository_is_a_reference_not_a_mirror() {
    let world = world();
    // Before the project took GitHub's issues, the person linked their own
    // issue to #7 and to #9 of the repository it will track.
    let link = |n: u64| {
        crate::domain::ExternalIssue::parse("github", &format!("nessalabs/alpha#{n}")).unwrap()
    };
    let native = world
        .service
        .create(owner(), person(), own_issue(vec![link(7), link(9)]))
        .await
        .unwrap();
    world.a.open(7, "Seven on GitHub");
    world.track("nessalabs/alpha").await;
    let first = world.run().await;
    // #7 gets a mirror of its own; #9 is not on GitHub, and nothing closes.
    assert_eq!((first.created, first.closed, first.renamed), (1, 0, 0));
    let mirror = world.mirror(7).await;
    assert_ne!(mirror.id, native.id, "a person's link is never adopted");
    let still = world
        .store
        .read(owner(), native.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (&still.title, still.status, still.version),
        (&native.title, native.status, native.version)
    );
    // #7 closing on GitHub closes its mirror, and only it.
    world
        .a
        .change(7, |issue| issue.state = OutsideState::Closed);
    assert_eq!(world.run().await.closed, 1);
    assert_eq!(world.mirror(7).await.status, Status::Done);
    let still = world.store.read(owner(), native.id).await.unwrap().unwrap();
    assert_eq!(
        (still.status, still.version),
        (native.status, native.version)
    );
}

#[tokio::test]
async fn an_old_mirror_behind_five_hundred_newer_issues_is_still_followed() {
    let world = world();
    world.a.open(1, "Oldest");
    world.track("nessalabs/alpha").await;
    assert_eq!(world.run().await.created, 1);
    // More than a list page of newer issues in the same project, made while
    // it took its issues from Nessa, push the mirror off any first page.
    world
        .sources
        .set(owner(), project(), None, None)
        .await
        .unwrap();
    for _ in 0..crate::application::MAX_LIST {
        world
            .service
            .create(owner(), person(), own_issue(Vec::new()))
            .await
            .unwrap();
    }
    world.track("nessalabs/alpha").await;
    world
        .a
        .change(1, |issue| issue.title = "Oldest, renamed".to_owned());
    let renamed = world.run().await;
    assert_eq!((renamed.created, renamed.renamed), (0, 1), "{renamed:?}");
    assert_eq!(world.mirror(1).await.title.as_str(), "Oldest, renamed");
    world
        .a
        .change(1, |issue| issue.state = OutsideState::Closed);
    assert_eq!(world.run().await.closed, 1);
    assert_eq!(world.mirror(1).await.status, Status::Done);
}
