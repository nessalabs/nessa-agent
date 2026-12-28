use super::ArtifactAccess;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_artifacts::application::{
    ArtifactOwner, ArtifactStore, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
};
use nessa_artifacts::infrastructure::{
    Faults, FaultyRecords, MemoryBytes, MemoryRecords, RecordsFault,
};
use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::{
    application::group_admin::GroupClosure, application::group_admin::GroupClosureReader,
};
use nessa_auth_ports::{
    domain::AppNamespace, domain::GroupId, domain::OrganizationId, domain::Owner, domain::OwnerRef,
    domain::PrincipalId,
};
use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;
use nessa_docs::application::{AccessAsk, DocAccess};
use nessa_docs::domain::{Author, AuthorKind, Caller, DocId, PersonId};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Team {
    left: AtomicBool,
    offline: AtomicBool,
}

impl GroupClosureReader for Team {
    fn closure(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        if self.offline.load(Ordering::SeqCst) {
            return Err(AccessError::Unavailable);
        }
        let member = principal.as_str() == "ben" && !self.left.load(Ordering::SeqCst);
        let groups = member.then(|| GroupId::new("team").unwrap());
        Ok(GroupClosure {
            revision: 1,
            groups: groups.into_iter().collect(),
            stands_for: None,
        })
    }
}

struct Gate {
    access: ArtifactAccess,
    store: ArtifactStore,
    faults: Faults<RecordsFault>,
    team: Arc<Team>,
}

fn organization(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn notes() -> AppNamespace {
    AppNamespace::extension("notes").unwrap()
}

impl Gate {
    fn new() -> Self {
        let faults = Faults::default();
        let records = FaultyRecords::new(Arc::<MemoryRecords>::default(), faults.clone());
        let store = ArtifactStore::new(Arc::new(records), Arc::<MemoryBytes>::default());
        let team = Arc::<Team>::default();
        let policy = CedarConversationAccessPolicy::new().unwrap();
        let policy = policy.with_groups(team.clone());
        Self {
            access: ArtifactAccess::new(store.clone(), Arc::new(policy)),
            store,
            faults,
            team,
        }
    }

    async fn publish(&self, id: &[u8; 16], owner: OwnerRef, app: AppNamespace) -> DocId {
        let id = ArtifactId::from_bytes(*id);
        let write = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner: ArtifactOwner {
                    owner: Owner::new(organization("org"), owner),
                    app,
                },
                name: ArtifactName::new("plan.md").unwrap(),
                fresh: id,
                place: nessa_artifacts::domain::Place::Top,
            },
            ask: VersionAsk::Publish,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Person,
                author: ActionContext::new("ana", "desktop", "publish").unwrap(),
                contributors: Vec::new(),
                recorded_at_ms: 1,
            },
        };
        self.store.write(b"plan".to_vec(), write).await.unwrap();
        DocId::new(id.to_string())
    }

    async fn asks(
        &self,
        doc: &DocId,
        person: &str,
        org: &str,
        app: AppNamespace,
    ) -> [Option<bool>; 2] {
        let caller = Caller {
            author: Author {
                kind: AuthorKind::Person,
                person: PersonId::new(person),
                surface: "desktop".into(),
            },
            organization: organization(org),
            app,
        };
        [
            self.access.may(doc, &caller, AccessAsk::Read).await,
            self.access.may(doc, &caller, AccessAsk::Write).await,
        ]
    }
}

const YES: [Option<bool>; 2] = [Some(true); 2];
const NO: [Option<bool>; 2] = [Some(false); 2];
const UNKNOWN: [Option<bool>; 2] = [None; 2];

#[tokio::test]
async fn spec_livedoc_015_only_the_owner_in_its_app() {
    let gate = Gate::new();
    let nessa = AppNamespace::DEFAULT;
    let ana = || OwnerRef::Person(PrincipalId::new("ana").unwrap());
    let mine = gate
        .publish(b"ana's own plan..", ana(), nessa.clone())
        .await;
    let theirs = gate.publish(b"made in an app..", ana(), notes()).await;
    assert_eq!(gate.asks(&mine, "ana", "org", nessa.clone()).await, YES);
    assert_eq!(gate.asks(&theirs, "ana", "org", notes()).await, YES);
    for (doc, person, org, app) in [
        (&mine, "kai", "org", nessa.clone()),
        (&mine, "ana", "elsewhere", nessa.clone()),
        (&mine, "ana", "org", notes()),
        (&theirs, "ana", "org", nessa.clone()),
        (&DocId::new("no-such-id"), "ana", "org", nessa.clone()),
        (&DocId::new("0".repeat(32)), "ana", "org", nessa.clone()),
    ] {
        assert_eq!(
            gate.asks(doc, person, org, app).await,
            NO,
            "{doc} {person} {org}"
        );
    }
}

#[tokio::test]
async fn spec_livedoc_015_a_teams_document() {
    let gate = Gate::new();
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    let doc = gate
        .publish(b"the team's plan.", team, AppNamespace::DEFAULT)
        .await;
    let ben = || gate.asks(&doc, "ben", "org", AppNamespace::DEFAULT);
    assert_eq!(ben().await, YES);
    assert_eq!(
        gate.asks(&doc, "kai", "org", AppNamespace::DEFAULT).await,
        NO
    );
    gate.team.offline.store(true, Ordering::SeqCst);
    assert_eq!(ben().await, UNKNOWN);
    gate.team.offline.store(false, Ordering::SeqCst);
    gate.team.left.store(true, Ordering::SeqCst);
    assert_eq!(ben().await, NO);
}

#[tokio::test]
async fn spec_livedoc_015_an_unreadable_store_is_no_answer() {
    let gate = Gate::new();
    let ana = OwnerRef::Person(PrincipalId::new("ana").unwrap());
    let doc = gate
        .publish(b"ana's own plan..", ana, AppNamespace::DEFAULT)
        .await;
    for _ in 0..2 {
        gate.faults.next(RecordsFault::OutcomeLost);
    }
    let asked = gate.asks(&doc, "ana", "org", AppNamespace::DEFAULT).await;
    assert_eq!(asked, UNKNOWN);
}
