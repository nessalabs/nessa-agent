use super::*;
use crate::application::{
    CreateIssue, IssueError, IssueFilter, IssueRef, IssueStore, IssuesService, MirrorExtras,
    MirrorPage, MirrorStore, MirrorWrite, PersonChange, RepoIdentity, Shared, SourceFuture,
};
use crate::domain::{
    provider_text, tracker_title, Actor, CommentBody, Description, Intent, Issue, Labels, Priority,
    ProviderFields, Status, ThreadId, Title,
};
use crate::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore};
use nessa_auth_ports::application::owner_moves::OwnerMoves;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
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

struct Github {
    id: u64,
    name: GithubRepo,
    issues: Mutex<BTreeMap<u64, (String, Status)>>,
    calls: AtomicUsize,
    paging: AtomicUsize,
    crashes: AtomicBool,
    hold: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
    bindings: Mutex<Vec<(MirrorBinding, u64)>>,
}

impl Github {
    fn new(id: u64, name: &str) -> Arc<Self> {
        Arc::new(Self {
            id,
            name: GithubRepo::parse(name).unwrap(),
            issues: Mutex::new(BTreeMap::new()),
            calls: AtomicUsize::new(0),
            paging: AtomicUsize::new(0),
            crashes: AtomicBool::new(false),
            hold: Mutex::new(None),
            bindings: Mutex::new(Vec::new()),
        })
    }

    fn open(&self, number: u64, title: &str) {
        self.issues
            .lock()
            .unwrap()
            .insert(number, (title.to_owned(), Status::Todo));
    }

    fn change(&self, number: u64, title: &str, status: Status) {
        self.issues
            .lock()
            .unwrap()
            .insert(number, (title.to_owned(), status));
    }

    fn hold_next(&self) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (began, began_rx) = oneshot::channel();
        let (release, release_rx) = oneshot::channel();
        *self.hold.lock().unwrap() = Some((began, release_rx));
        (began_rx, release)
    }

    fn handle(&self, number: u64) -> String {
        format!("node-{}-{number}", self.id)
    }
}

struct Hub {
    repos: Vec<Arc<Github>>,
    store: Arc<LocalIssueStore>,
    clock: Arc<Clock>,
}

impl GithubRepos for Hub {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
        let found = self
            .repos
            .iter()
            .find(|github| github.name == *name)
            .map(|github| RepoIdentity {
                id: github.id,
                name: github.name.clone(),
            });
        Box::pin(async move { found.ok_or(SourceError::NotFound) })
    }
}

fn fields(title: &str, status: Status) -> ProviderFields {
    ProviderFields {
        title: tracker_title(title),
        text: provider_text("body", None),
        status,
        labels: Labels::default(),
    }
}

impl Hub {
    async fn page(&self, github: &Github, binding: MirrorBinding) -> SyncReport {
        let at = self.clock.now_millis();
        let scope = crate::application::github_scope(github.id);
        let moved = SyncReport {
            ended: Some(RunEnd::SourceMoved),
            ..SyncReport::default()
        };
        let Ok(Ok(set)) = self
            .store
            .mirror_scopes(binding.clone(), vec![scope.clone()], at)
            .await
        else {
            return moved;
        };
        let row = set.rows.into_iter().find(|row| row.scope == scope).unwrap();
        let hold = github.hold.lock().unwrap().take();
        if let Some((began, release)) = hold {
            let _ = began.send(());
            let _ = release.await;
        }
        let left = github.paging.load(Ordering::SeqCst);
        let more = left > 0
            && github
                .paging
                .compare_exchange(left, left - 1, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok();
        let issues = github.issues.lock().unwrap().clone();
        let handles = issues.keys().map(|number| github.handle(*number)).collect();
        let links = self
            .store
            .mirror_links(binding.clone(), handles)
            .await
            .unwrap();
        let writes = if more {
            Vec::new()
        } else {
            issues
                .iter()
                .map(|(number, (title, status))| {
                    let handle = github.handle(*number);
                    let item = github.name.issue(*number).unwrap().to_string();
                    let link = links.iter().find(|link| link.handle == handle);
                    MirrorWrite::Share {
                        version: format!("{title}-{}", status.as_str()),
                        extras: MirrorExtras {
                            native: Some(format!("{{\"number\":{number}}}")),
                            url: None,
                            state: None,
                            status: Some(*status),
                        },
                        issue: Shared::for_read(
                            link,
                            &binding.project,
                            &item,
                            fields(title, *status),
                            at,
                        )
                        .unwrap(),
                        handle,
                        item,
                    }
                })
                .collect()
        };
        let committed = self
            .store
            .commit_mirror_page(
                binding,
                MirrorPage {
                    scope: scope.clone(),
                    epoch: row.epoch,
                    scan: row.scanning,
                    from: row.next_from().map(str::to_owned),
                    next: Some(format!("c{}", github.calls.load(Ordering::SeqCst))),
                    more,
                    writes,
                    at,
                },
            )
            .await;
        match committed {
            Ok(Ok(effect)) => SyncReport {
                opened: effect.opened.len(),
                followed: effect.followed,
                withdrawn: effect.withdrawn.len(),
                more,
                ended: None,
            },
            _ => moved,
        }
    }
}

impl GithubMirrors for Hub {
    fn sync(&self, binding: MirrorBinding, repository: u64) -> MirrorsFuture<'_> {
        Box::pin(async move {
            let github = self
                .repos
                .iter()
                .find(|github| github.id == repository)
                .unwrap()
                .clone();
            github.calls.fetch_add(1, Ordering::SeqCst);
            assert!(
                !github.crashes.swap(false, Ordering::SeqCst),
                "this sync crashes"
            );
            github
                .bindings
                .lock()
                .unwrap()
                .push((binding.clone(), repository));
            self.page(&github, binding).await
        })
    }
}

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
    let clock = Arc::new(Clock(AtomicI64::new(1_000_000)));
    let a = Github::new(101, "nessalabs/alpha");
    let b = Github::new(202, "nessalabs/beta");
    let path = directory.path().join("private/issues.sqlite3");
    let (store, reset) = LocalIssueStore::open_or_reset(&path).unwrap();
    assert!(!reset);
    let store = Arc::new(store);
    let told = Arc::new(Told::default());
    let hub = Arc::new(Hub {
        repos: vec![a.clone(), b.clone()],
        store: store.clone(),
        clock: clock.clone(),
    });
    let sources = IssueSources::new(
        store.clone(),
        Some(hub.clone()),
        Some(hub),
        clock.clone(),
        told.clone(),
    );
    let service = IssuesService::new(
        store.clone(),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        clock.clone(),
    )
    .with_sources(sources.clone());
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
    Owner::person(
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
            .set(
                owner(),
                project(),
                Some(repo(name)),
                None,
                &OwnerMoves::default().steady().await,
            )
            .await
            .unwrap()
    }

    async fn run(&self) -> SyncReport {
        self.sources.run_once(owner(), project()).await
    }

    async fn all_of(&self, owner: Owner, project: ProjectId) -> Vec<Issue> {
        self.service
            .list(
                owner,
                IssueFilter {
                    project: Some(project),
                    include_closed: true,
                    ..IssueFilter::default()
                },
                None,
            )
            .await
            .unwrap()
            .issues
    }

    async fn all(&self) -> Vec<Issue> {
        self.all_of(owner(), project()).await
    }

    async fn mirror(&self, number: u64) -> Issue {
        let row = self.row().await;
        let link = self
            .store
            .mirror_links(
                MirrorBinding {
                    owner: owner(),
                    project: project(),
                    registration: GITHUB_REGISTRATION.to_owned(),
                    version: row.version,
                },
                vec![self.a.handle(number)],
            )
            .await
            .unwrap()
            .pop()
            .expect("a mirror");
        self.store
            .read(owner(), link.issue.unwrap())
            .await
            .unwrap()
            .unwrap()
    }

    async fn row(&self) -> SourceRow {
        self.store
            .source(owner(), project())
            .await
            .unwrap()
            .unwrap()
    }
}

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
async fn a_github_source_is_read_by_the_built_in_provider_under_its_own_version() {
    let world = world();
    world.a.open(1, "Fix export");
    world.a.open(2, "Crash on start");
    let tracked = world.track("nessalabs/alpha").await;
    let first = world.run().await;
    assert_eq!((first.opened, first.ended), (2, None));
    let (binding, repository) = world.a.bindings.lock().unwrap()[0].clone();
    assert_eq!(repository, 101);
    assert_eq!(binding.registration, GITHUB_REGISTRATION);
    assert_eq!(binding.version, tracked.row.unwrap().version);
    let before: Vec<_> = world
        .all()
        .await
        .into_iter()
        .map(|issue| issue.id)
        .collect();
    let again = world.run().await;
    assert_eq!((again.opened, again.withdrawn), (0, 0));
    let after: Vec<_> = world
        .all()
        .await
        .into_iter()
        .map(|issue| issue.id)
        .collect();
    assert_eq!(after, before);
}

#[tokio::test]
async fn a_change_on_github_follows_the_same_issue() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    let before = world.mirror(1).await;
    world.a.change(1, "Fix export (Safari)", Status::Done);
    assert_eq!(world.run().await.followed, 1);
    let after = world.mirror(1).await;
    assert_eq!(after.id, before.id);
    assert_eq!(after.title.as_str(), "Fix export (Safari)");
    assert_eq!(after.status, Status::Done);
}

#[tokio::test]
async fn a_run_whose_source_moved_on_mid_read_keeps_nothing() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    let (began, release) = world.a.hold_next();
    let sources = world.sources.clone();
    let run = tokio::spawn(async move { sources.run_once(owner(), project()).await });
    began.await.unwrap();
    world.track("nessalabs/beta").await;
    release.send(()).unwrap();
    assert_eq!(run.await.unwrap().ended, Some(RunEnd::SourceMoved));
    assert!(world.all().await.is_empty());
}

#[tokio::test]
async fn a_paging_read_runs_again_until_the_scan_ends() {
    let world = world();
    world.sources.set_autorun(true);
    world.a.open(1, "Fix export");
    world.a.paging.store(2, Ordering::SeqCst);
    world.track("nessalabs/alpha").await;
    settled(&world).await;
    assert_eq!(world.a.calls.load(Ordering::SeqCst), 3);
    assert_eq!(world.all().await.len(), 1);
}

#[tokio::test]
async fn triggers_during_a_run_make_exactly_one_more_run() {
    let world = world();
    world.sources.set_autorun(true);
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    settled(&world).await;
    let before = world.a.calls.load(Ordering::SeqCst);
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
    assert_eq!(world.a.calls.load(Ordering::SeqCst) - before, 2);
    assert!(world.told.0.load(Ordering::SeqCst) >= 2);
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
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    assert_eq!(
        world
            .sources
            .run_once(owner_named("x"), default.clone())
            .await
            .opened,
        1
    );
    assert!(world
        .all_of(owner_named("y"), default.clone())
        .await
        .is_empty());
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
async fn a_mirror_keeps_its_lead_and_split_while_github_changes_it() {
    let world = world();
    world.a.open(1, "Fix export");
    world.track("nessalabs/alpha").await;
    world.run().await;
    let mirror = world.mirror(1).await;
    let led = world
        .service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(mirror.id.clone()),
            mirror.version,
            PersonChange::HandTo(ThreadId::new("lead").unwrap()),
            &OwnerMoves::default().steady().await,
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
    world
        .service
        .comment(
            owner(),
            person(),
            IssueRef::Id(mirror.id.clone()),
            crate::application::NewComment {
                named: None,
                body: CommentBody::new("on it").unwrap(),
                intent: Intent::Note,
            },
            crate::application::CommentFrom::Owner {
                surface: "desktop".to_owned(),
            },
        )
        .await
        .unwrap();
    world.a.change(1, "Fix export (Safari)", Status::Todo);
    world.run().await;
    let followed = world.mirror(1).await;
    assert_eq!(followed.title.as_str(), "Fix export (Safari)");
    assert_eq!(followed.status, Status::Working);
    assert_eq!(
        followed.lead.map(|lead| lead.thread),
        Some(ThreadId::new("lead").unwrap())
    );
}

#[tokio::test]
async fn a_persons_link_to_the_tracked_repository_is_never_adopted() {
    let world = world();
    let link = |n: u64| {
        crate::domain::ExternalIssue::parse("github", &format!("nessalabs/alpha#{n}")).unwrap()
    };
    let native = world
        .service
        .create(
            owner(),
            person(),
            own_issue(vec![link(7)]),
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    world.a.open(7, "Seven on GitHub");
    world.track("nessalabs/alpha").await;
    assert_eq!(world.run().await.opened, 1);
    let mirror = world.mirror(7).await;
    assert_ne!(mirror.id, native.id, "a person's link is never adopted");
    let still = world.store.read(owner(), native.id).await.unwrap().unwrap();
    assert_eq!(
        (&still.title, still.status, still.version),
        (&native.title, native.status, native.version)
    );
}

#[tokio::test]
async fn a_github_project_opens_no_top_level_issue_of_its_own_pending_included() {
    let world = world();
    let create = || CreateIssue {
        named: None,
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
            .create(
                owner(),
                person(),
                create(),
                &OwnerMoves::default().steady().await
            )
            .await
            .err(),
        Some(IssueError::SourcedElsewhere)
    );
    assert_eq!(
        world.sources.sync(owner(), project()).await,
        Err(SourceRefused::Pending)
    );
    assert_eq!(world.run().await, SyncReport::default());
    world.sources.arm(owner(), project()).await.unwrap();
    assert_eq!(
        world
            .service
            .create(
                owner(),
                person(),
                create(),
                &OwnerMoves::default().steady().await
            )
            .await
            .err(),
        Some(IssueError::SourcedElsewhere)
    );
    world
        .sources
        .set(
            owner(),
            project(),
            None,
            None,
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    assert!(world
        .service
        .create(
            owner(),
            person(),
            create(),
            &OwnerMoves::default().steady().await
        )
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
            .set(
                owner(),
                project(),
                None,
                Some(version + 1),
                &OwnerMoves::default().steady().await
            )
            .await,
        Err(SourceRefused::Stale)
    );
    let same = world
        .sources
        .set(
            owner(),
            project(),
            Some(repo("nessalabs/alpha")),
            Some(version),
            &OwnerMoves::default().steady().await,
        )
        .await
        .unwrap();
    assert_eq!(same.row.unwrap().version, version);
    assert_eq!(
        world
            .sources
            .set(
                owner(),
                project(),
                Some(repo("nessalabs/nowhere")),
                None,
                &OwnerMoves::default().steady().await
            )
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
    world.track("nessalabs/alpha").await;
    world.clock.pass(PENDING_FOR_MS + 1);
    assert_eq!(world.sources.sweep_pending().await.unwrap(), 0);
}

#[tokio::test]
async fn a_made_project_keeps_its_source_when_a_refused_create_dropped_it() {
    let world = world();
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
    drop(
        world
            .sources
            .making(owner(), ProjectId::new("ch_other").unwrap())
            .await,
    );
    drop(first);
    drop(second.await.unwrap());
    drop(world.sources.making(owner(), project()).await);
}

#[tokio::test]
async fn a_late_create_under_the_same_request_keeps_the_source_another_armed() {
    let world = world();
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
        named: None,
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
async fn spec_keptjob_007_a_crashed_sync_ends_and_the_next_one_runs() {
    let world = world();
    world.sources.set_autorun(true);
    world.a.open(1, "Fix export");
    world.a.crashes.store(true, Ordering::SeqCst);
    world.track("nessalabs/alpha").await;
    settled(&world).await;
    let crashed = world.sources.view(owner(), project()).await.unwrap();
    assert!(crashed.runner != RunnerState::Syncing);
    let calls = world.a.calls.load(Ordering::SeqCst);
    assert!(calls > 0);

    world.sources.trigger(owner(), project());
    settled(&world).await;

    assert!(world.a.calls.load(Ordering::SeqCst) > calls);
}
