use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_conversation::domain::ChannelId;
use nessa_issues::application::{SourceKind, SourceState};
use nessa_issues::domain::GithubRepo;

use crate::projects::IssueOrigins;

struct Origin<'a> {
    origins: &'a dyn IssueOrigins,
    owner: Owner,
    project: ChannelId,
}

type Seen = (Option<String>, SourceState);

fn name(kind: &SourceKind) -> Option<String> {
    match kind {
        SourceKind::Github(github) => Some(github.name.to_string()),
        _ => None,
    }
}

fn repository(name: &str) -> GithubRepo {
    GithubRepo::parse(name).expect("a repository")
}

fn a_projects_id(request: &str) -> ChannelId {
    let mut bytes = [0; 10];
    for (byte, given) in bytes.iter_mut().zip(request.bytes().rev()) {
        *byte = given;
    }
    ChannelId::from_random(bytes)
}

impl<'a> Origin<'a> {
    fn new(origins: &'a dyn IssueOrigins, request: &str) -> Self {
        let organization = OrganizationId::new("org").expect("an organization");
        let person = PrincipalId::new("person").expect("a person");
        let owner = Owner::person(organization, person);
        Self {
            origins,
            project: a_projects_id(request),
            owner,
        }
    }

    async fn set_aside(&self, repo: &str) -> SourceKind {
        let repo = repository(repo);
        let kind = self.origins.set_aside(&self.owner, &self.project, &repo);
        kind.await.expect("sets aside")
    }

    async fn let_go(&self) {
        let gone = self.origins.let_go(&self.owner, &self.project);
        gone.await.expect("lets go");
    }

    async fn arm(&self, kind: SourceKind) -> Seen {
        let view = self.origins.arm(&self.owner, &self.project, kind).await;
        let view = view.expect("arms");
        (name(&view.kind), view.state)
    }

    async fn seen(&self) -> Seen {
        let view = self.origins.view(&self.owner, &self.project).await;
        let view = view.expect("a view");
        (name(&view.kind), view.state)
    }
}

const FIRST: &str = "acme/app";
const SECOND: &str = "acme/site";

fn pending(repo: &str) -> Seen {
    (Some(repo.to_owned()), SourceState::Pending)
}

fn armed(repo: &str) -> Seen {
    (Some(repo.to_owned()), SourceState::Armed)
}

const NONE: Seen = (None, SourceState::Armed);

pub async fn issue_origins_contract(origins: &dyn IssueOrigins) {
    let project = Origin::new(origins, "let-go");
    assert_eq!(project.seen().await, NONE);
    let kind = project.set_aside(FIRST).await;
    assert_eq!(name(&kind).as_deref(), Some(FIRST));
    assert_eq!(project.seen().await, pending(FIRST));
    let kind = project.set_aside(SECOND).await;
    assert_eq!(name(&kind).as_deref(), Some(SECOND));
    assert_eq!(project.seen().await, pending(SECOND));
    project.let_go().await;
    assert_eq!(project.seen().await, NONE);

    let project = Origin::new(origins, "armed");
    let kind = project.set_aside(FIRST).await;
    assert_eq!(project.arm(kind.clone()).await, armed(FIRST));
    project.let_go().await;
    assert_eq!(project.seen().await, armed(FIRST));
    let kept = project.set_aside(SECOND).await;
    assert_eq!(name(&kept).as_deref(), Some(FIRST));
    assert_eq!(project.seen().await, armed(FIRST));

    let gone = Origin::new(origins, "gone-meanwhile");
    assert_eq!(gone.arm(kind).await, armed(FIRST));

    let first = origins.turn(&project.owner, &project.project).await;
    assert!(first.is_some());
    let second = origins.turn(&project.owner, &project.project);
    tokio::pin!(second);
    for _ in 0..10 {
        tokio::select! {
            biased;
            _ = &mut second => panic!("two turns at once"),
            () = tokio::task::yield_now() => {}
        }
    }
    drop(first);
    assert!(second.await.is_some());
}
