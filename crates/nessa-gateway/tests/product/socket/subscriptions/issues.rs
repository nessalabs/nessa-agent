use nessa_auth::application::owner_moves::OwnerMoves;
use super::*;
use nessa_issues::application::{CreateIssue, IssueRef, IssuesService, PersonChange};
use nessa_issues::domain::{Actor, Description, IssueEdit, Labels, Priority, ProjectId, Title};
use nessa_auth::domain::Owner;
use nessa_issues::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock};

pub(super) struct IssueFixture {
    pub(super) state: ProductRouteState,
    pub(super) session: AuthenticatedSession,
    pub(super) service: Arc<IssuesService>,
    pub(super) path: std::path::PathBuf,
    _directory: TempDir,
}

fn issues_at(path: &std::path::Path) -> Arc<IssuesService> {
    Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(path).unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ))
}

impl IssueFixture {
    pub(super) async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("issues.sqlite3");
        let service = issues_at(&path);
        let (state, authority) = fixture(MembershipRole::Member);
        grants(&authority, &nessa_types::permissions::person_and(&[]));
        let state = state.with_issues(service.clone());
        let session = authenticate(&state).await;
        Self {
            state,
            session,
            service,
            path,
            _directory: directory,
        }
    }

    pub(super) fn restart(&mut self, recreate: bool) {
        if recreate {
            self.path = self.path.with_file_name("issues-recreated.sqlite3");
        }
        self.service = issues_at(&self.path);
        self.state = self.state.clone().with_issues(self.service.clone());
    }

    pub(super) fn connect(&self) -> Client {
        connect(self.state.clone(), &self.session)
    }

    pub(super) fn owner(&self) -> Owner {
        let context = self.session.context();
        Owner::person(
            context.organization_id().clone(),
            context.principal_id().clone(),
        )
    }

    pub(super) fn author(&self) -> Actor {
        Actor::Person(self.session.context().principal_id().clone())
    }

    pub(super) async fn open(&self, title: &str) -> nessa_issues::domain::Issue {
        self.open_under(title, None).await
    }

    pub(super) async fn open_under(
        &self,
        title: &str,
        parent: Option<&nessa_issues::domain::Issue>,
    ) -> nessa_issues::domain::Issue {
        self.service
            .create(self.owner(), self.author(), CreateIssue {
                    named: None,
                    project: ProjectId::new("default").unwrap(),
                    title: Title::new(title).unwrap(),
                    description: Description::default(),
                    priority: Priority::None,
                    labels: Labels::default(),
                    parent: parent.map(|issue| IssueRef::Id(issue.id.clone())),
                    external: Vec::new(),
                    lead: None,
                }, &OwnerMoves::default().steady().await)
            .await
            .unwrap()
    }

    pub(super) async fn close(&self, issue: &nessa_issues::domain::Issue) {
        let now = self
            .service
            .issue(self.owner(), IssueRef::Id(issue.id.clone()))
            .await
            .unwrap();
        self.service
            .person_change(self.owner(), self.author(), IssueRef::Id(issue.id.clone()), now.version, PersonChange::Move(nessa_issues::domain::PersonMove::Close), &OwnerMoves::default().steady().await)
            .await
            .unwrap();
    }

    pub(super) async fn retitle(&self, issue: &nessa_issues::domain::Issue, title: &str) {
        let now = self
            .service
            .issue(self.owner(), IssueRef::Id(issue.id.clone()))
            .await
            .unwrap();
        self.service
            .person_change(self.owner(), self.author(), IssueRef::Id(issue.id.clone()), now.version, PersonChange::Edit(IssueEdit {
                    title: Some(Title::new(title).unwrap()),
                    ..IssueEdit::default()
                }), &OwnerMoves::default().steady().await)
            .await
            .unwrap();
    }
}

impl IssueFixture {
    pub(super) async fn open_in(&self, project: &str, title: &str) -> nessa_issues::domain::Issue {
        self.service
            .create(self.owner(), self.author(), CreateIssue {
                    named: None,
                    project: ProjectId::new(project).unwrap(),
                    title: Title::new(title).unwrap(),
                    description: Description::default(),
                    priority: Priority::None,
                    labels: Labels::default(),
                    parent: None,
                    external: Vec::new(),
                    lead: None,
                }, &OwnerMoves::default().steady().await)
            .await
            .unwrap()
    }
}

struct SignedIn;

impl nessa_issues::application::LinkedWorkSource for SignedIn {
    fn generation(&self) -> Option<nessa_issues::application::SignInMark> {
        Some((1, 1))
    }

    fn read<'a>(
        &'a self,
        _: &'a [nessa_issues::domain::GithubIssueRef],
    ) -> nessa_issues::application::SourceFuture<'a, nessa_issues::domain::LinkedWork> {
        Box::pin(async { Ok(nessa_issues::domain::LinkedWork::default()) })
    }
}

struct Unheard;

impl nessa_issues::application::LinkedWorkNotifier for Unheard {
    fn changed(&self, _: &Owner, _: &ProjectId) {}
}

pub(super) fn issues_with_source(
    path: &std::path::Path,
    policy: CedarIssuePolicyEvaluator,
) -> (
    Arc<IssuesService>,
    Arc<nessa_issues::application::LinkedWorkReads>,
) {
    let store = Arc::new(LocalIssueStore::open(path).unwrap());
    struct Wake(IssuesService);
    impl nessa_issues::application::SourceNotifier for Wake {
        fn source_changed(&self, owner: &Owner, project: &ProjectId) {
            self.0.wake(owner, project);
        }
    }
    let service = IssuesService::new(store.clone(), Arc::new(policy), Arc::new(SystemWallClock));
    let sources = nessa_issues::application::IssueSources::new(
        store.clone(),
        None,
        None,
        Arc::new(SystemWallClock),
        Arc::new(Wake(service.clone())),
    );
    let linked = Arc::new(nessa_issues::application::LinkedWorkReads::new(
        Arc::new(SignedIn),
        Arc::new(SystemWallClock),
        Arc::new(Unheard),
    ));
    let service = service.with_sources(sources).with_linked(linked.clone());
    (Arc::new(service), linked)
}

#[cfg(unix)]
#[path = "restricted.rs"]
mod restricted;

#[path = "issue_slots.rs"]
mod slots;
