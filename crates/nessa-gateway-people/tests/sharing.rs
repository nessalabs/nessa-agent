use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::application::group_admin::{
    GroupAdmin, GroupAdminError, GroupChangeOutcome, GroupChangeRequest, GroupMember, GroupsView,
    OwnerReach, OwnerWorkStores, ReachedGroup, ReachingPerson,
};
use nessa_auth::application::ports::{
    AccessAdmission, AccessError, AccessHold, AccessReader, Clock, PortFuture,
};
use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::domain::{
    CredentialId, Group, GroupId, GroupName, GroupStatus, MembershipRole, OrganizationId, Owner,
    OwnerRef, PersonName, PrincipalId,
};
use nessa_contract_people::methods::{
    SharesGetCandidates, SharesList, SharesListReceived, SharesListSessions, SharesRevoke,
    SharesSet,
};
use nessa_contract_people::shapes::SharesListSessionsResult;
use nessa_conversation::application::{
    OrgQualifiedShareSubject, ReceivedCursor, ResourceShare, ResourceShareReceipt,
    ResourceShareTransition, ShareAnswer, ShareAsk, SharedTarget, SharedWork, MAX_RECEIVED_PAGE,
};
use nessa_gateway_frame::testing::{admitted, owner, person, SignedIn};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_gateway_people::{Eligible, NotShared, SharedChats, SharingArea, WhoReaches, WorkShares};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

const NOW: u64 = 1_000;

struct At;

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

struct Shares {
    fails: Option<NotShared>,
    linked: Result<Option<OrganizationId>, NotShared>,
    held: Vec<ResourceShare>,
    asked: Mutex<Vec<(String, ShareAsk)>>,
    after: Mutex<Vec<Option<ReceivedCursor>>>,
    named: Mutex<Vec<String>>,
    sign_in: Arc<()>,
    holding: AtomicUsize,
}

impl Default for Shares {
    fn default() -> Self {
        Self {
            fails: None,
            linked: Ok(None),
            held: Vec::new(),
            asked: Mutex::default(),
            after: Mutex::default(),
            named: Mutex::default(),
            sign_in: Arc::default(),
            holding: AtomicUsize::new(0),
        }
    }
}

impl Shares {
    fn failing(error: NotShared) -> Self {
        Self {
            fails: Some(error),
            ..Self::default()
        }
    }

    fn told<T>(&self, answer: T) -> Result<T, NotShared> {
        self.fails.map_or(Ok(answer), Err)
    }
}

#[async_trait]
impl WorkShares for Shares {
    async fn linked_organization(&self) -> Result<Option<OrganizationId>, NotShared> {
        self.linked.clone()
    }

    fn is_active(&self, _: &OrganizationId, person: &PrincipalId) -> Result<bool, NotShared> {
        Ok(person.as_str() == "grace")
    }

    async fn change(
        &self,
        _: &Caller,
        request: String,
        ask: ShareAsk,
        _: u64,
        eligible: Eligible<'_>,
    ) -> Result<ShareAnswer, NotShared> {
        let granting = matches!(ask.transition, ResourceShareTransition::Grant { .. });
        self.asked.lock().unwrap().push((request, ask));
        let holding = Arc::strong_count(&self.sign_in) - 1;
        self.holding.fetch_add(holding, Ordering::SeqCst);
        self.told(())?;
        if granting && !eligible.await? {
            return Ok(ShareAnswer::SubjectNotFound);
        }
        Ok(ShareAnswer::Done(ResourceShareReceipt {
            applied: true,
            revision: Some(4),
        }))
    }

    async fn on(
        &self,
        _: &Caller,
        _: SharedKind,
        _: String,
    ) -> Result<Vec<ResourceShare>, NotShared> {
        self.told(self.held.clone())
    }

    async fn received(
        &self,
        _: &Caller,
        person: &PrincipalId,
        after: Option<ReceivedCursor>,
    ) -> Result<Vec<ResourceShare>, NotShared> {
        self.named.lock().unwrap().push(person.as_str().to_owned());
        self.after.lock().unwrap().push(after);
        self.told(self.held.clone())
    }

    async fn work(&self, _: &SharedTarget) -> Result<Option<SharedWork>, NotShared> {
        Ok(Some(SharedWork {
            owner: Owner::person(org(), PrincipalId::new("ada").unwrap()),
            title: Some("Plan".to_owned()),
            lead: None,
        }))
    }

    async fn any_live(
        &self,
        _: &OrganizationId,
        _: &[OwnerRef],
        _: u64,
    ) -> Result<bool, NotShared> {
        unreachable!("only an enterprise's offers ask")
    }

    async fn subjects_elsewhere(
        &self,
        _: &OrganizationId,
        _: u64,
    ) -> Result<Vec<OrgQualifiedShareSubject>, NotShared> {
        unreachable!("only an enterprise's offers ask")
    }
}

struct Chats(Option<NotShared>);

#[async_trait]
impl SharedChats for Chats {
    async fn in_project(
        &self,
        _: &Caller,
        project: &str,
    ) -> Result<SharesListSessionsResult, NotShared> {
        assert_eq!(project, "roadmap");
        self.0.map_or_else(
            || {
                Ok(SharesListSessionsResult {
                    items: Vec::new(),
                    complete: true,
                })
            },
            Err,
        )
    }
}

struct Teams {
    reach: Option<AccessError>,
    groups: Option<GroupAdminError>,
}

impl GroupAdmin for Teams {
    fn owners<'a>(
        &'a self,
        _: &'a OrganizationId,
        asking: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        let people = [
            ("ada", Some("Ada")),
            ("grace", Some("Grace")),
            ("kim", None),
        ];
        let people = people.into_iter().map(|(id, name)| ReachingPerson {
            principal: PrincipalId::new(id).unwrap(),
            name: name.map(|name| PersonName::new(name).unwrap()),
            you: id == asking.as_str(),
        });
        let everyone = ReachedGroup {
            id: GroupId::new("everyone").unwrap(),
            name: GroupName::new("Acme").unwrap(),
            depth: 0,
            people: people.collect(),
        };
        let reach = OwnerReach {
            revision: 1,
            groups: vec![everyone],
        };
        Box::pin(async move { self.reach.map_or(Ok(reach), Err) })
    }

    fn groups<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, GroupsView, GroupAdminError> {
        let group = |id: &str, name: &str, parent: Option<&str>, status| Group {
            id: GroupId::new(id).unwrap(),
            organization: org(),
            parent: parent.map(|parent| GroupId::new(parent).unwrap()),
            name: GroupName::new(name).unwrap(),
            status,
        };
        let member = |membership: &str, principal: &str, group: &str| GroupMember {
            group: GroupId::new(group).unwrap(),
            membership: nessa_auth::domain::MembershipId::new(membership).unwrap(),
            principal: PrincipalId::new(principal).unwrap(),
            name: None,
            role: MembershipRole::Member,
        };
        let active = GroupStatus::Active;
        let view = GroupsView {
            revision: 1,
            groups: vec![
                group("mobile", "Mobile", Some("design"), active),
                group("design", "Design", Some("everyone"), active),
                group("gone", "Gone", Some("everyone"), GroupStatus::Deleted),
                group("everyone", "Acme", None, active),
            ],
            members: vec![
                member("m1", "grace", "mobile"),
                member("m2", "ada", "design"),
                member("m3", "left", "design"),
                member("m4", "grace", "design"),
            ],
        };
        Box::pin(async move { self.groups.map_or(Ok(view), Err) })
    }

    fn change<'a>(
        &'a self,
        _: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        unreachable!("sharing changes no group")
    }
}

struct Admission(Option<Arc<()>>);

impl AccessAdmission for Admission {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold> {
        Box::pin(async move {
            let kept = self.0.clone().ok_or(AccessError::CredentialRevoked)?;
            let ada = SignedIn::now("ada", "acme", MembershipRole::Admin);
            Ok(AccessHold::held(ada.read(credential).await?, kept))
        })
    }
}

struct World {
    shares: Arc<Shares>,
    chats: Chats,
    teams: Teams,
    admission: Option<Arc<Admission>>,
}

impl World {
    fn of(shares: Shares) -> Self {
        Self {
            shares: Arc::new(shares),
            chats: Chats(None),
            teams: Teams {
                reach: None,
                groups: None,
            },
            admission: None,
        }
    }

    fn area(self) -> SharingArea {
        SharingArea {
            shares: Some(self.shares),
            chats: Some(Arc::new(self.chats)),
            groups: Arc::new(self.teams),
            admission: self.admission.map(|held| held as Arc<dyn AccessAdmission>),
            offers: None,
            clock: Arc::new(At),
            reaches: None,
        }
    }
}

fn org() -> OrganizationId {
    OrganizationId::new("acme").unwrap()
}

fn ada() -> Caller {
    owner(person("ada", "acme"))
}

fn grant(kind: &str, id: &str) -> Value {
    let mut params = revoke(kind, id);
    params["access"] = "comment".into();
    params["endsAtMs"] = 9_000.into();
    params["ifRevision"] = 3.into();
    params
}

fn revoke(kind: &str, id: &str) -> Value {
    json!({
        "requestId": "r1",
        "resource": {"kind": "session", "id": "c1"},
        "subject": {"kind": kind, "id": id},
    })
}

fn listing() -> Value {
    json!({"resource": {"kind": "session", "id": "c1"}})
}

fn share(id: &str, ends_at_ms: Option<u64>) -> ResourceShare {
    ResourceShare {
        target: SharedTarget {
            organization: org(),
            kind: SharedKind::Conversation,
            id: id.to_owned(),
        },
        subject: OwnerRef::Person(PrincipalId::new("grace").unwrap()),
        role: ShareRole::Read,
        ends_at_ms,
        shared_by: PrincipalId::new("ada").unwrap(),
        shared_at_ms: 500,
        revision: 2,
    }
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn work_is_shared_with_an_active_person_or_a_live_team() {
    let cases = [
        ("person", "grace", true),
        ("person", "left", false),
        ("group", "design", true),
        ("group", "gone", false),
        ("group", "never", false),
    ];
    for (kind, id, taken) in cases {
        let world = World::of(Shares::default());
        let shares = world.shares.clone();
        let answer = ask::<SharesSet>(&world.area(), &ada(), grant(kind, id)).await;
        let done = json!({"requestId": "r1", "applied": true, "revision": 4});
        let expected = if taken {
            Ok(done)
        } else {
            nothing("share_subject_not_found")
        };
        assert_eq!(answer, expected, "{kind} {id}");
        let asked = shares.asked.lock().unwrap();
        let (request, asked) = &asked[0];
        assert_eq!(request, "r1");
        assert_eq!(
            (asked.kind, asked.id.as_str()),
            (SharedKind::Conversation, "c1")
        );
        assert_eq!((asked.subject.kind(), asked.subject.id()), (kind, id));
        assert_eq!(asked.expected_revision, Some(3));
        let wanted = ResourceShareTransition::Grant {
            role: ShareRole::Comment,
            ends_at_ms: Some(9_000),
        };
        assert_eq!(asked.transition, wanted);
    }
}

#[tokio::test]
async fn a_share_is_taken_back_from_someone_who_has_left() {
    let world = World::of(Shares::default());
    let shares = world.shares.clone();
    let answer = ask::<SharesRevoke>(&world.area(), &ada(), revoke("person", "left")).await;
    assert!(answer.is_ok(), "{answer:?}");
    let asked = shares.asked.lock().unwrap();
    assert_eq!(asked[0].1.transition, ResourceShareTransition::Revoke);
}

#[tokio::test]
async fn only_the_linked_organization_is_shared_with_without_an_enterprise() {
    for (theirs, taken) in [("beta", true), ("other", false)] {
        let linked = Shares {
            linked: Ok(Some(OrganizationId::new("beta").unwrap())),
            ..Shares::default()
        };
        let mut params = grant("person", "kai");
        params["subject"]["organizationId"] = theirs.into();
        let answer = ask::<SharesSet>(&World::of(linked).area(), &ada(), params).await;
        assert_eq!(answer.is_ok(), taken, "{theirs}: {answer:?}");
    }
    let unreadable = Shares {
        linked: Err(NotShared::Unavailable),
        ..Shares::default()
    };
    let world = World::of(unreadable);
    let shares = world.shares.clone();
    let mut params = grant("person", "kai");
    params["subject"]["organizationId"] = "beta".into();
    let answer = ask::<SharesSet>(&world.area(), &ada(), params).await;
    assert_eq!(answer, nothing("unavailable"));
    assert!(shares.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn what_no_work_or_subject_can_be_is_refused_before_anything_is_asked() {
    let wrong = [
        ("resource", json!({"kind": "galaxy", "id": "c1"})),
        ("resource", json!({"kind": "session", "id": ""})),
        ("subject", json!({"kind": "galaxy", "id": "grace"})),
        ("subject", json!({"kind": "person", "id": ""})),
        ("subject", json!({"kind": "person", "id": "org:beta/kai"})),
        (
            "subject",
            json!({"kind": "person", "id": "kai", "organizationId": ""}),
        ),
    ];
    for (field, value) in wrong {
        let mut params = grant("person", "grace");
        params[field] = value.clone();
        let world = World::of(Shares::default());
        let shares = world.shares.clone();
        let area = world.area();
        let refused = ask::<SharesSet>(&area, &ada(), params.clone()).await;
        assert_eq!(refused, nothing("invalid_request"), "{value}");
        params.as_object_mut().unwrap().remove("access");
        params.as_object_mut().unwrap().remove("endsAtMs");
        let refused = ask::<SharesRevoke>(&area, &ada(), params).await;
        assert_eq!(refused, nothing("invalid_request"), "{value}");
        assert!(shares.asked.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_gwcall_002_a_share_refusal_says_whether_it_happened() {
    let cases = [
        (NotShared::Invalid, nothing("invalid_request")),
        (NotShared::NotFound, nothing("share_not_found")),
        (NotShared::Changed, nothing("revision_moved")),
        (NotShared::Unavailable, unknown("unavailable")),
    ];
    for (error, expected) in cases {
        let area = World::of(Shares::failing(error)).area();
        let granted = ask::<SharesSet>(&area, &ada(), grant("person", "grace")).await;
        assert_eq!(granted, expected, "{error:?}");
        let revoked = ask::<SharesRevoke>(&area, &ada(), revoke("person", "grace")).await;
        assert_eq!(revoked, expected, "{error:?}");
    }
    let full = World::of(Shares::failing(NotShared::Full)).area();
    let refused = ask::<SharesSet>(&full, &ada(), grant("person", "grace")).await;
    assert_eq!(refused, nothing("share_limit_reached"));
    let missing = World::of(Shares::failing(NotShared::NotFound)).area();
    let refused = ask::<SharesList>(&missing, &ada(), listing()).await;
    assert_eq!(refused, nothing("share_not_found"));
}

#[tokio::test]
async fn teams_that_cannot_be_read_stop_a_share_before_it_is_saved() {
    let mut world = World::of(Shares::default());
    world.teams.groups = Some(GroupAdminError::Unavailable);
    let refused = ask::<SharesSet>(&world.area(), &ada(), grant("group", "design")).await;
    assert_eq!(refused, nothing("unavailable"));
}

#[tokio::test]
async fn a_read_that_fails_says_the_shares_are_unavailable() {
    let unavailable = Err("unavailable");
    let code = |answer: Result<Value, Said>| answer.map(drop).map_err(|(_, code, _)| code);
    let area = World::of(Shares::failing(NotShared::Unavailable)).area();
    let listed = ask::<SharesList>(&area, &ada(), listing()).await;
    assert_eq!(code(listed), unavailable);
    let received = ask::<SharesListReceived>(&area, &ada(), json!({})).await;
    assert_eq!(code(received), unavailable);
    let mut world = World::of(Shares::default());
    world.chats = Chats(Some(NotShared::Unavailable));
    let project = json!({"projectId": "roadmap"});
    let chats = ask::<SharesListSessions>(&world.area(), &ada(), project).await;
    assert_eq!(code(chats), unavailable);
}

#[tokio::test]
async fn a_gateway_without_conversations_can_still_say_who_is_here() {
    let area = SharingArea {
        shares: None,
        chats: None,
        ..World::of(Shares::default()).area()
    };
    let unavailable = nothing("unavailable");
    let granted = ask::<SharesSet>(&area, &ada(), grant("person", "grace")).await;
    assert_eq!(granted, unavailable);
    let revoked = ask::<SharesRevoke>(&area, &ada(), revoke("person", "grace")).await;
    assert_eq!(revoked, unavailable);
    let listed = ask::<SharesList>(&area, &ada(), listing()).await;
    assert_eq!(listed, unavailable);
    let received = ask::<SharesListReceived>(&area, &ada(), json!({})).await;
    assert_eq!(received, unavailable);
    let project = json!({"projectId": "roadmap"});
    let chats = ask::<SharesListSessions>(&area, &ada(), project).await;
    assert_eq!(chats, unavailable);
    let found = ask::<SharesGetCandidates>(&area, &ada(), json!({})).await;
    assert!(found.is_ok(), "{found:?}");
}

#[tokio::test]
async fn every_change_holds_the_callers_sign_in_until_it_is_saved() {
    let mut world = World::of(Shares::default());
    let shares = world.shares.clone();
    world.admission = Some(Arc::new(Admission(Some(shares.sign_in.clone()))));
    let area = world.area();
    for (kind, id) in [("person", "grace"), ("group", "design")] {
        let granted = ask::<SharesSet>(&area, &ada(), grant(kind, id)).await;
        assert!(granted.is_ok(), "{granted:?}");
    }
    let revoked = ask::<SharesRevoke>(&area, &ada(), revoke("person", "grace")).await;
    assert!(revoked.is_ok(), "{revoked:?}");
    let idle = Arc::strong_count(&shares.sign_in) - 1;
    assert_eq!(idle, 1, "only the admission itself still has the sign-in");
    assert_eq!(shares.holding.load(Ordering::SeqCst), 3 * (idle + 1));

    let mut world = World::of(Shares::default());
    world.admission = Some(Arc::new(Admission(None)));
    let shares = world.shares.clone();
    let refused = ask::<SharesSet>(&world.area(), &ada(), grant("person", "grace")).await;
    assert_eq!(refused, nothing("unavailable"));
    assert!(shares.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_list_shows_each_share_with_the_work_it_opens() {
    let held = Shares {
        held: vec![share("c1", Some(NOW))],
        ..Shares::default()
    };
    let area = World::of(held).area();
    let listed = ask::<SharesList>(&area, &ada(), listing()).await.unwrap();
    let shown = json!({
        "resource": {"kind": "session", "id": "c1"},
        "owner": {"kind": "person", "id": "ada"},
        "title": "Plan",
        "subject": {"kind": "person", "id": "grace"},
        "access": "read",
        "endsAtMs": NOW,
        "sharedBy": "ada",
        "sharedAtMs": 500,
        "revision": 2,
    });
    assert_eq!(listed, json!({"items": [shown], "serverNowMs": NOW}));
}

#[tokio::test]
async fn a_share_that_has_ended_tells_its_receiver_nothing_of_the_work() {
    let held = Shares {
        held: vec![share("c1", Some(NOW)), share("c2", Some(NOW + 1))],
        ..Shares::default()
    };
    let area = World::of(held).area();
    let received = ask::<SharesListReceived>(&area, &ada(), json!({}))
        .await
        .unwrap();
    assert_eq!(received["items"][0].get("title"), None);
    assert_eq!(received["items"][0].get("owner"), None);
    assert_eq!(received["items"][1]["title"], "Plan");
    assert_eq!(received.get("next"), None);
}

#[tokio::test]
async fn a_full_page_of_received_shares_names_where_to_go_on() {
    let page = (0..MAX_RECEIVED_PAGE).map(|number| share(&format!("c{number}"), None));
    let world = World::of(Shares {
        held: page.collect(),
        ..Shares::default()
    });
    let shares = world.shares.clone();
    let area = world.area();
    let received = ask::<SharesListReceived>(&area, &ada(), json!({}))
        .await
        .unwrap();
    let next = received["next"].clone();
    let last = format!("c{}", MAX_RECEIVED_PAGE - 1);
    let resource = json!({"kind": "session", "id": last});
    let subject = json!({"kind": "person", "id": "grace"});
    assert_eq!(next, json!({"resource": resource, "subject": subject}));
    let more = ask::<SharesListReceived>(&area, &ada(), json!({ "after": next })).await;
    assert!(more.is_ok());
    let after = shares.after.lock().unwrap().clone();
    assert_eq!(after[0], None);
    let after = after[1].as_ref().unwrap();
    assert_eq!((after.kind, &after.id), (SharedKind::Conversation, &last));
    assert_eq!(after.subject.id(), "grace");
    let wrong = json!({"after": {"resource": {"kind": "galaxy", "id": "c"}, "subject": subject}});
    let refused = ask::<SharesListReceived>(&area, &ada(), wrong).await;
    assert_eq!(refused, nothing("invalid_request"));
}

#[tokio::test]
async fn a_shared_project_lists_its_chats() {
    let area = World::of(Shares::default()).area();
    let chats = ask::<SharesListSessions>(&area, &ada(), json!({"projectId": "roadmap"})).await;
    assert_eq!(chats, Ok(json!({"items": [], "complete": true})));
}

#[tokio::test]
async fn candidates_are_the_people_and_live_teams_you_first() {
    let area = World::of(Shares::default()).area();
    let grace = owner(person("grace", "acme"));
    let found = ask::<SharesGetCandidates>(&area, &grace, json!({})).await;
    let people = json!([
        {"principalId": "grace", "displayName": "Grace", "you": true},
        {"principalId": "ada", "displayName": "Ada", "you": false},
        {"principalId": "kim", "you": false},
    ]);
    let teams = json!([
        {"id": "everyone", "name": "Acme", "people": 3},
        {"id": "design", "name": "Design", "people": 2},
        {"id": "mobile", "name": "Mobile", "people": 1},
    ]);
    let everyone = json!({"people": people, "teams": teams, "complete": true});
    assert_eq!(found, Ok(everyone));
    let found = ask::<SharesGetCandidates>(&area, &grace, json!({"query": "GRA"})).await;
    let found = found.unwrap();
    assert_eq!(found["people"], json!([people[0]]));
    assert_eq!(found["teams"], json!([]));
}

#[tokio::test]
async fn a_plugin_reads_what_its_person_may_share_and_was_sent() {
    let world = World::of(Shares::default());
    let shares = world.shares.clone();
    let area = world.area();
    let plugin = |acts_for: &str| {
        let app = AdmittedAs::App {
            app: ExtensionAppId::new("app-notes").unwrap(),
            person: PrincipalId::new(acts_for).unwrap(),
            project: None,
        };
        admitted(person("app:notes", "acme"), app)
    };
    for acts_for in ["ada", "grace"] {
        let found = ask::<SharesGetCandidates>(&area, &plugin(acts_for), json!({})).await;
        let found = found.unwrap();
        assert_eq!(found["people"][0]["principalId"], acts_for);
        assert_eq!(found["people"][0]["you"], true);
        let received = ask::<SharesListReceived>(&area, &plugin(acts_for), json!({})).await;
        assert!(received.is_ok());
    }
    assert_eq!(*shares.named.lock().unwrap(), ["ada", "grace"]);
}

#[tokio::test]
async fn candidates_that_cannot_be_read_are_told_apart() {
    let ends = |teams| async move {
        let mut world = World::of(Shares::default());
        world.teams = teams;
        ask::<SharesGetCandidates>(&world.area(), &ada(), json!({})).await
    };
    let away = Some(AccessError::Unavailable);
    let away = ends(Teams {
        reach: away,
        groups: None,
    });
    assert_eq!(away.await, nothing("unavailable"));
    let gone = Some(AccessError::Denied);
    let gone = ends(Teams {
        reach: gone,
        groups: None,
    });
    assert_eq!(gone.await, nothing("invalid_request"));
    let groups = Some(GroupAdminError::Unavailable);
    let groups = ends(Teams {
        reach: None,
        groups,
    });
    assert_eq!(groups.await, nothing("unavailable"));
}

#[tokio::test]
async fn share_set_and_revoke_notify_who_reaches() {
    #[derive(Default)]
    struct Told(std::sync::atomic::AtomicUsize);

    impl WhoReaches for Told {
        fn may_have_changed(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    let told = Arc::new(Told::default());
    let mut area = World::of(Shares::default()).area();
    area.reaches = Some(told.clone());
    let granted = ask::<SharesSet>(&area, &ada(), grant("person", "grace")).await;
    assert!(granted.is_ok(), "{granted:?}");
    assert_eq!(told.0.load(std::sync::atomic::Ordering::SeqCst), 1);
    let revoked = ask::<SharesRevoke>(&area, &ada(), revoke("person", "grace")).await;
    assert!(revoked.is_ok(), "{revoked:?}");
    assert_eq!(told.0.load(std::sync::atomic::Ordering::SeqCst), 2);
}
