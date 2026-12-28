use super::*;
use nessa_auth::{domain::OrganizationId, domain::PrincipalId};
use nessa_issues::application::{
    GithubSource, IssueFuture, IssueStore, MirrorCard, MirrorLinkRow, MirrorPage, MirrorRefusal,
    PageEffect, ScopeRow, ScopeSet, SourceKind, SourceStore, GITHUB_REGISTRATION,
};
use nessa_issues::domain::{GithubRepo, IssueId, ProjectId, Status};
use nessa_issues::infrastructure::LocalIssueStore;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scripted {
    world: PathBuf,
    node: PathBuf,
    started: AtomicUsize,
    stuck: Arc<AtomicUsize>,
}

struct Stuck {
    process: Box<dyn HarnessControl>,
    left: Arc<AtomicUsize>,
}

impl HarnessControl for Stuck {
    fn cleanup(
        &mut self,
        grace: std::time::Duration,
        kill_timeout: std::time::Duration,
    ) -> nessa_agent_ports::agent_execution::providers::HarnessCleanupFuture<'_> {
        let left = self.left.load(Ordering::SeqCst);
        if left > 0 {
            self.left.store(left - 1, Ordering::SeqCst);
            return Box::pin(async {
                Err(nessa_agent_ports::agent_execution::agents::AgentError::CleanupUncertain)
            });
        }
        self.process.cleanup(grace, kill_timeout)
    }
}

impl ProviderProcesses for Scripted {
    fn start(&self, data: &Path, _lease: &GithubLease) -> Result<HarnessProcess, NotStarted> {
        assert!(data.is_dir(), "each owner's provider has its own directory");
        self.started.fetch_add(1, Ordering::SeqCst);
        let process = crate::local_programs_tests::supervised()
            .start(ProgramStart {
                executable: &self.node,
                arguments: &[Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../scripts/providers/mcp-scripted-provider.mjs")
                    .into_os_string()],
                workspace: &self.world,
                environment: &[],
            })
            .map_err(|_| NotStarted::Failed)?;
        Ok(HarnessProcess {
            input: process.input,
            output: process.output,
            control: Box::new(Stuck {
                process: process.control,
                left: self.stuck.clone(),
            }),
        })
    }
}

struct SignIns {
    held: std::sync::atomic::AtomicBool,
    checks_before_end: Mutex<Option<usize>>,
    renew: Mutex<Renewed>,
    renewed: AtomicUsize,
}

impl SignIns {
    fn new(held: bool, renew: Renewed) -> Arc<Self> {
        Arc::new(Self {
            held: std::sync::atomic::AtomicBool::new(held),
            checks_before_end: Mutex::new(None),
            renew: Mutex::new(renew),
            renewed: AtomicUsize::new(0),
        })
    }
}

impl GithubSignIns for SignIns {
    fn lease(&self) -> Option<GithubLease> {
        Some(GithubLease::for_tests(
            nessa_github::domain::GithubAccount {
                id: 1,
                login: "octo".to_owned(),
            },
            nessa_github::domain::AccessToken::new("token".to_owned()).unwrap(),
        ))
    }

    fn holds(&self, _lease: &GithubLease) -> bool {
        let mut left = self.checks_before_end.lock().unwrap();
        if let Some(count) = left.as_mut() {
            if *count == 0 {
                self.held.store(false, Ordering::SeqCst);
            } else {
                *count -= 1;
            }
        }
        self.held.load(Ordering::SeqCst)
    }

    fn renew<'a>(&'a self, _lease: &'a GithubLease) -> BoxFuture<'a, Renewed> {
        self.renewed.fetch_add(1, Ordering::SeqCst);
        let answer = self.renew.lock().unwrap().clone();
        Box::pin(async move { answer })
    }
}

struct Wall;

impl WallClock for Wall {
    fn now_millis(&self) -> i64 {
        50
    }
}

fn node() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join("node"))
            .find(|path| path.is_file())
    })
}

fn owner() -> Owner {
    Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("p").unwrap(),
    )
}

fn item(number: u64, title: &str) -> Value {
    json!({
        "scope": github_scope(7),
        "item": format!("nessalabs/alpha#{number}"),
        "version": format!("v-{title}"),
        "title": title,
        "state": "todo",
        "native": { "number": number },
    })
}

#[tokio::test]
async fn spec_provider_017_the_built_in_provider_adopts_a_legacy_mirror_and_records_its_sync() {
    let Some(node) = node() else {
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let store = Arc::new(LocalIssueStore::open(&path).unwrap());
    let project = ProjectId::new("ch_a").unwrap();
    let row = store
        .put_source(
            owner(),
            project.clone(),
            SourceKind::Github(GithubSource {
                repo_id: 7,
                name: GithubRepo::parse("nessalabs/alpha").unwrap(),
            }),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let legacy = store
        .create(
            owner(),
            nessa_issues::application::new_mirror(
                &project,
                "nessalabs/alpha#3",
                nessa_issues::domain::ProviderFields {
                    title: nessa_issues::domain::tracker_title("Old title"),
                    text: nessa_issues::domain::provider_text("body", None),
                    status: Status::Todo,
                    labels: Default::default(),
                },
                5,
            )
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    nessa_data::local::rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO provider_adoptions (organization_id, owner_kind, owner_id, project, \
             registration, scope, number, issue, item, seen) \
             VALUES ('org', 'person', 'p', 'ch_a', ?1, ?2, 3, ?3, 'nessalabs/alpha#3', 'open')",
            nessa_data::local::rusqlite::params![
                GITHUB_REGISTRATION,
                github_scope(7),
                legacy.id.as_str()
            ],
        )
        .unwrap();
    let world = directory.path().join("world");
    nessa_local_storage::create_directory(&world).unwrap();
    std::fs::write(
        world.join("world.json"),
        json!({
            "items": { "node-3": item(3, "New title"), "node-4": item(4, "Fresh") },
            "log": [],
            "floor": 0,
            "page": 100,
        })
        .to_string(),
    )
    .unwrap();
    let processes = Arc::new(Scripted {
        world,
        node,
        started: AtomicUsize::new(0),
        stuck: Arc::default(),
    });
    let host = BuiltInGithub::new(
        processes.clone(),
        SignIns::new(true, Renewed::Valid),
        directory.path().join("providers/github"),
        store.clone(),
        store.clone(),
        super::super::mcp::tests::connections(),
        Arc::new(Wall),
    );
    let binding = MirrorBinding {
        owner: owner(),
        project: project.clone(),
        registration: GITHUB_REGISTRATION.to_owned(),
        version: row.version,
    };
    let report = host.sync(binding.clone(), 7).await;
    assert_eq!((report.opened, report.ended), (1, None), "{report:?}");
    assert_eq!(processes.started.load(Ordering::SeqCst), 1);
    let adopted = store
        .read(owner(), legacy.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(adopted.title.as_str(), "New title");
    let saved = store.source(owner(), project).await.unwrap().unwrap();
    assert_eq!(saved.outcome, Some(SyncOutcome::Complete));
    let moved = MirrorBinding {
        version: row.version + 1,
        ..binding
    };
    assert_eq!(host.sync(moved, 7).await.ended, Some(RunEnd::SourceMoved));
}

#[tokio::test]
async fn spec_provider_026_built_in_github_comment_goes_once() {
    let Some(node) = node() else {
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
    let project = ProjectId::new("ch_a").unwrap();
    let row = store
        .put_source(
            owner(),
            project.clone(),
            SourceKind::Github(GithubSource {
                repo_id: 7,
                name: GithubRepo::parse("nessalabs/alpha").unwrap(),
            }),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let world = directory.path().join("world");
    nessa_local_storage::create_directory(&world).unwrap();
    let entry = item(3, "Fix export");
    std::fs::write(
        world.join("world.json"),
        json!({ "items": { "node-3": entry }, "log": [], "floor": 0, "page": 100 }).to_string(),
    )
    .unwrap();
    let host = BuiltInGithub::new(
        Arc::new(Scripted {
            world: world.clone(),
            node,
            started: AtomicUsize::new(0),
            stuck: Arc::default(),
        }),
        SignIns::new(true, Renewed::Valid),
        directory.path().join("providers/github"),
        store.clone(),
        store.clone(),
        super::super::mcp::tests::connections(),
        Arc::new(Wall),
    );
    let binding = MirrorBinding {
        owner: owner(),
        project,
        registration: GITHUB_REGISTRATION.to_owned(),
        version: row.version,
    };
    assert_eq!(host.sync(binding.clone(), 7).await.opened, 1);
    let link = store
        .mirror_links(binding.clone(), vec!["node-3".to_owned()])
        .await
        .unwrap()
        .pop()
        .unwrap();
    let decide = || -> BoxFuture<'_, WriteDecision> {
        Box::pin(async {
            WriteDecision {
                permitted: true,
                policies: vec!["test".to_owned()],
            }
        })
    };
    let outcome = host
        .write(
            "p".to_owned(),
            ProviderWrite {
                binding,
                scope: link.scope,
                handle: "node-3".to_owned(),
                version: link.version,
                intent: "intent-1".to_owned(),
                act: nessa_issues::application::WriteAct::Comment {
                    body: "on it".to_owned(),
                },
            },
            &decide,
        )
        .await;
    assert!(
        matches!(outcome, WriteOutcome::Applied { comment: Some(_) }),
        "{outcome:?}"
    );
    let state: Value =
        serde_json::from_slice(&std::fs::read(world.join("world.json")).unwrap()).unwrap();
    assert_eq!(
        state["posted"],
        json!([{ "handle": "node-3", "body": "on it" }])
    );
}

struct Revoking {
    _directory: tempfile::TempDir,
    store: Arc<LocalIssueStore>,
    world: PathBuf,
    node: PathBuf,
    binding: MirrorBinding,
    providers: PathBuf,
}

async fn revoking(node: PathBuf) -> Revoking {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
    let project = ProjectId::new("ch_a").unwrap();
    let row = store
        .put_source(
            owner(),
            project.clone(),
            SourceKind::Github(GithubSource {
                repo_id: 7,
                name: GithubRepo::parse("nessalabs/alpha").unwrap(),
            }),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let world = directory.path().join("world");
    nessa_local_storage::create_directory(&world).unwrap();
    std::fs::write(
        world.join("world.json"),
        json!({ "items": { "node-3": item(3, "Fix export") }, "log": [], "floor": 0, "page": 100 })
            .to_string(),
    )
    .unwrap();
    Revoking {
        providers: directory.path().join("providers/github"),
        _directory: directory,
        store,
        world,
        node,
        binding: MirrorBinding {
            owner: owner(),
            project,
            registration: GITHUB_REGISTRATION.to_owned(),
            version: row.version,
        },
    }
}

impl Revoking {
    fn host(&self, sign_ins: Arc<SignIns>) -> BuiltInGithub {
        BuiltInGithub::new(
            Arc::new(Scripted {
                world: self.world.clone(),
                node: self.node.clone(),
                started: AtomicUsize::new(0),
                stuck: Arc::default(),
            }),
            sign_ins,
            self.providers.clone(),
            self.store.clone(),
            self.store.clone(),
            super::super::mcp::tests::connections(),
            Arc::new(Wall),
        )
    }

    fn revoke(&self) {
        let path = self.world.join("world.json");
        let mut world: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        world["revoked"] = json!([github_scope(7)]);
        std::fs::write(&path, world.to_string()).unwrap();
    }

    async fn shared(&self) -> bool {
        self.store
            .mirror_links(self.binding.clone(), vec!["node-3".to_owned()])
            .await
            .unwrap()
            .pop()
            .is_some_and(|link| link.shared)
    }
}

#[tokio::test]
async fn a_revoked_answer_under_a_token_the_gateway_has_since_refreshed_withdraws_nothing() {
    let Some(node) = node() else {
        return;
    };
    let world = revoking(node).await;
    let sign_ins = SignIns::new(true, Renewed::Valid);
    assert_eq!(
        world
            .host(sign_ins)
            .sync(world.binding.clone(), 7)
            .await
            .opened,
        1
    );
    world.revoke();
    let refreshed = SignIns::new(
        true,
        Renewed::Refreshed(GithubLease::for_tests(
            nessa_github::domain::GithubAccount {
                id: 1,
                login: "octo".to_owned(),
            },
            nessa_github::domain::AccessToken::new("fresh".to_owned()).unwrap(),
        )),
    );
    let report = world
        .host(refreshed.clone())
        .sync(world.binding.clone(), 7)
        .await;
    assert_eq!(refreshed.renewed.load(Ordering::SeqCst), 1);
    assert_eq!(
        (report.ended, report.more, report.withdrawn),
        (None, true, 0),
        "{report:?}"
    );
    assert!(
        world.shared().await,
        "the mirror stays while the token is renewed"
    );
    let gone = SignIns::new(true, Renewed::Gone);
    let report = world.host(gone).sync(world.binding.clone(), 7).await;
    assert_eq!(report.ended, Some(RunEnd::SignedOut));
    assert!(
        world.shared().await,
        "a dead sign-in withdraws nothing either"
    );
    let valid = SignIns::new(true, Renewed::Valid);
    let report = world.host(valid).sync(world.binding.clone(), 7).await;
    assert_eq!(report.ended, Some(RunEnd::Revoked));
    assert!(
        !world.shared().await,
        "a revocation the gateway's own sign-in confirms withdraws"
    );
}

#[tokio::test]
async fn a_run_whose_sign_in_ended_commits_no_page_and_reads_as_not_connected() {
    let Some(node) = node() else {
        return;
    };
    let world = revoking(node).await;
    let report = world
        .host(SignIns::new(false, Renewed::Valid))
        .sync(world.binding.clone(), 7)
        .await;
    assert_eq!(
        (report.opened, report.ended),
        (0, Some(RunEnd::SignedOut)),
        "{report:?}"
    );
    assert!(!world.shared().await);
    let saved = world
        .store
        .source(owner(), world.binding.project.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.outcome, Some(SyncOutcome::NotConnected));
}

#[tokio::test]
async fn a_slot_read_answered_after_its_sign_in_ended_is_not_shown() {
    let Some(node) = node() else {
        return;
    };
    let world = revoking(node).await;
    let held = SignIns::new(true, Renewed::Valid);
    let job = world
        .host(held)
        .slot_read(&owner(), async { true }, offers())
        .await;
    assert!(matches!(
        job,
        crate::providers::slot_reads::SlotJob::Offers {
            answer: Some(Ok(_)),
            ..
        }
    ));
    let ending = SignIns::new(true, Renewed::Valid);
    *ending.checks_before_end.lock().unwrap() = Some(1);
    let job = world
        .host(ending)
        .slot_read(&owner(), async { true }, offers())
        .await;
    assert!(
        matches!(
            job,
            crate::providers::slot_reads::SlotJob::Offers {
                answer: Some(Err(crate::providers::slots::SlotError::Unavailable)),
                ..
            }
        ),
        "an answer read under a sign-in that ended meanwhile is dropped"
    );
}

fn offers() -> crate::providers::slot_reads::SlotJob {
    crate::providers::slot_reads::SlotJob::Offers {
        scope: github_scope(7),
        answer: None,
    }
}

fn lease() -> GithubLease {
    GithubLease::for_tests(
        nessa_github::domain::GithubAccount {
            id: 1,
            login: "octo".to_owned(),
        },
        nessa_github::domain::AccessToken::new("token".to_owned()).unwrap(),
    )
}

#[tokio::test]
async fn an_owner_whose_provider_was_not_confirmed_stopped_starts_no_second_one() {
    let Some(node) = node() else {
        return;
    };
    let world = revoking(node).await;
    let processes = Arc::new(Scripted {
        world: world.world.clone(),
        node: world.node.clone(),
        started: AtomicUsize::new(0),
        stuck: Arc::new(AtomicUsize::new(2)),
    });
    let host = BuiltInGithub::new(
        processes.clone(),
        SignIns::new(true, Renewed::Valid),
        world.providers.clone(),
        world.store.clone(),
        world.store.clone(),
        super::super::mcp::tests::connections(),
        Arc::new(Wall),
    );
    let opened = host
        .open(&owner(), Wait::Person, &lease())
        .await
        .ok()
        .unwrap();
    assert!(!opened.finish().await, "the first cleanup is not confirmed");
    assert!(
        matches!(
            host.open(&owner(), Wait::Person, &lease()).await,
            Err(NotStarted::Failed)
        ),
        "an unconfirmed cleanup that fails again refuses the next open"
    );
    assert_eq!(processes.started.load(Ordering::SeqCst), 1);
    let opened = host
        .open(&owner(), Wait::Person, &lease())
        .await
        .ok()
        .unwrap();
    assert_eq!(
        processes.started.load(Ordering::SeqCst),
        2,
        "a confirmed cleanup lets the next provider start"
    );
    assert!(opened.finish().await);
}

#[tokio::test]
async fn an_owner_whose_provider_turn_was_dropped_confirms_it_stopped_before_another() {
    let Some(node) = node() else {
        return;
    };
    let world = revoking(node).await;
    let processes = Arc::new(Scripted {
        world: world.world.clone(),
        node: world.node.clone(),
        started: AtomicUsize::new(0),
        stuck: Arc::new(AtomicUsize::new(1)),
    });
    let host = BuiltInGithub::new(
        processes.clone(),
        SignIns::new(true, Renewed::Valid),
        world.providers.clone(),
        world.store.clone(),
        world.store.clone(),
        super::super::mcp::tests::connections(),
        Arc::new(Wall),
    );
    drop(
        host.open(&owner(), Wait::Person, &lease())
            .await
            .ok()
            .unwrap(),
    );
    assert!(
        matches!(
            host.open(&owner(), Wait::Person, &lease()).await,
            Err(NotStarted::Failed)
        ),
        "a dropped turn leaves its process to be confirmed stopped first"
    );
    assert_eq!(processes.started.load(Ordering::SeqCst), 1);
    let opened = host
        .open(&owner(), Wait::Person, &lease())
        .await
        .ok()
        .unwrap();
    assert_eq!(processes.started.load(Ordering::SeqCst), 2);
    assert!(opened.finish().await);
}

#[tokio::test]
async fn the_provider_starts_with_its_own_sign_in_and_folder() {
    use nessa_agent_ports::local_programs::stand_in::StandInPrograms;
    use tokio::io::AsyncReadExt;
    let programs = StandInPrograms::default().install("/nessa", |program| {
        assert_eq!(program.arguments, ["issue-provider", "github"]);
        assert_eq!(program.workspace, Path::new("/owner"));
        program
            .environment
            .iter()
            .map(|(name, value)| format!("{name}={value}\n"))
            .collect::<String>()
            .into_bytes()
    });
    let lease = SignIns::new(true, Renewed::Gone).lease().unwrap();
    let serve = |executable: &str| {
        ServeGithub::new(
            executable.into(),
            vec![
                ("PATH".to_owned(), "/bin".to_owned()),
                (HANDED_TOKEN.to_owned(), "someone-elses".to_owned()),
            ],
            Arc::new(programs.clone()),
        )
        .unwrap()
        .start(Path::new("/owner"), &lease)
    };
    let mut report = String::new();
    serve("/nessa")
        .unwrap()
        .output
        .read_to_string(&mut report)
        .await
        .unwrap();
    assert_eq!(
        report,
        "PATH=/bin\nNESSA_PROVIDER_DATA=/owner\nNESSA_PROVIDER_GITHUB_TOKEN=token\n\
         NESSA_PROVIDER_GITHUB_ACCOUNT=1\nNESSA_PROVIDER_GITHUB_LOGIN=octo\n"
    );
    assert_eq!(serve("/elsewhere").err(), Some(NotStarted::Failed));
}

struct Holding {
    store: Arc<LocalIssueStore>,
    commits_left: AtomicUsize,
    held: tokio::sync::Notify,
}

impl Holding {
    fn after(store: Arc<LocalIssueStore>, commits: usize) -> Arc<Self> {
        Arc::new(Self {
            store,
            commits_left: AtomicUsize::new(commits),
            held: tokio::sync::Notify::new(),
        })
    }
}

impl MirrorStore for Holding {
    fn mirror_scopes(
        &self,
        binding: MirrorBinding,
        attested: Vec<String>,
        at: i64,
    ) -> IssueFuture<'_, Result<ScopeSet, MirrorRefusal>> {
        self.store.mirror_scopes(binding, attested, at)
    }

    fn mirror_links(
        &self,
        binding: MirrorBinding,
        handles: Vec<String>,
    ) -> IssueFuture<'_, Vec<MirrorLinkRow>> {
        self.store.mirror_links(binding, handles)
    }

    fn commit_mirror_page(
        &self,
        binding: MirrorBinding,
        page: MirrorPage,
    ) -> IssueFuture<'_, Result<PageEffect, MirrorRefusal>> {
        let left = self.commits_left.load(Ordering::SeqCst);
        if left == 0 {
            self.held.notify_one();
            return Box::pin(std::future::pending());
        }
        self.commits_left.store(left - 1, Ordering::SeqCst);
        self.store.commit_mirror_page(binding, page)
    }

    fn mirror_cards(
        &self,
        binding: MirrorBinding,
        limit: usize,
    ) -> IssueFuture<'_, (Vec<MirrorCard>, bool)> {
        self.store.mirror_cards(binding, limit)
    }

    fn mirror_card(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> IssueFuture<'_, Option<MirrorCard>> {
        self.store.mirror_card(binding, issue)
    }

    fn mirror_synced(
        &self,
        binding: MirrorBinding,
        outcome: SyncOutcome,
        at: i64,
    ) -> IssueFuture<'_, Result<(), MirrorRefusal>> {
        self.store.mirror_synced(binding, outcome, at)
    }

    fn restart_scan(
        &self,
        binding: MirrorBinding,
        scope: String,
        epoch: u64,
    ) -> IssueFuture<'_, Result<ScopeRow, MirrorRefusal>> {
        self.store.restart_scan(binding, scope, epoch)
    }
}

async fn cut_off_after(commits: usize) -> Option<(SyncReport, Option<SyncOutcome>)> {
    let world = revoking(node()?).await;
    std::fs::write(
        world.world.join("world.json"),
        json!({
            "items": { "node-3": item(3, "One"), "node-4": item(4, "Two"), "node-5": item(5, "Three") },
            "log": [],
            "floor": 0,
            "page": 1,
        })
        .to_string(),
    )
    .unwrap();
    let holding = Holding::after(world.store.clone(), commits);
    let mut host = world.host(SignIns::new(true, Renewed::Valid));
    host.mirrors = holding.clone();
    let (report, ()) = tokio::join!(host.sync(world.binding.clone(), 7), async {
        holding.held.notified().await;
        tokio::time::pause();
        tokio::time::advance(MCP_EXCHANGE_TIMEOUT).await;
        tokio::time::resume();
    });
    let saved = world
        .store
        .source(owner(), world.binding.project.clone())
        .await
        .unwrap()
        .unwrap();
    if commits > 0 {
        let next = world
            .host(SignIns::new(true, Renewed::Valid))
            .sync(world.binding.clone(), 7)
            .await;
        assert_eq!((next.opened, next.more, next.ended), (2, false, None));
    }
    Some((report, saved.outcome))
}

#[tokio::test]
async fn spec_provider_017_a_run_cut_off_after_a_saved_page_goes_on_at_once() {
    let Some((report, outcome)) = cut_off_after(1).await else {
        return;
    };
    assert_eq!(
        (report.opened, report.more, report.ended),
        (1, true, None),
        "{report:?}"
    );
    assert_eq!(outcome, Some(SyncOutcome::Paging));
}

#[tokio::test]
async fn spec_provider_017_a_run_cut_off_before_any_page_waits_for_the_timer() {
    let Some((report, outcome)) = cut_off_after(0).await else {
        return;
    };
    assert_eq!(
        (report.opened, report.more, report.ended),
        (0, false, Some(RunEnd::Unavailable)),
        "{report:?}"
    );
    assert_eq!(outcome, Some(SyncOutcome::Unreachable));
}
