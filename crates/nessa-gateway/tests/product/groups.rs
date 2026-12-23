//! `group.*` against a real registry: Cedar admits only an organization
//! admin, the registry decides every rule, and each refusal reaches the wire
//! as its own code.
use super::socket::{
    dispatch as socket_dispatch,
    route_fixture::{fixture, snapshot_with},
};
use super::state::ProductRouteState;
use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::adapters::local::{BootstrapRequest, LocalCredentialStore};
use nessa_auth::application::credential_admin::{CredentialIssuePurpose, IssueCredentialRequest};
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::application::group_admin::{GroupResources, OwnerWorkStores, WorkStore};
use nessa_auth::application::ports::{AccessError, CredentialEvidence};
use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
use nessa_auth::domain::{GroupRefusal, MembershipRole, MembershipStatus, Owner};
use nessa_gateway_people::{GroupsArea, OwnersArea, PeopleArea, Roster, WhoReaches};
use nessa_protocol::product::generated::{
    GroupListResult, GroupMemberView, GroupMembersResult, GroupView,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

fn grant(action: &str) -> CredentialGrantDto {
    CredentialGrantDto {
        action: action.into(),
        resource: ResourceDto {
            organization_id: "organization".into(),
            id: "gateway".into(),
        },
    }
}

/// A registry whose admin is the fixture's own principal, with a second
/// member, "reader-membership".
pub(crate) fn registry(directory: &tempfile::TempDir) -> Arc<LocalCredentialStore> {
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let store = LocalCredentialStore::open(
        &auth,
        "credentials.json",
        Arc::new(CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
    store
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: OrganizationInputDto {
                id: "organization".into(),
            },
            principal: PrincipalInputDto {
                id: "principal".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Ada".to_owned()),
            },
            membership: MembershipInputDto {
                id: "membership".into(),
                principal_id: "principal".into(),
                organization_id: "organization".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "credential".into(),
            issued_at: 50,
            expires_at: None,
            grants: vec![grant("credential.manage")],
        })
        .unwrap();
    store
        .issue_sync(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: "reader".into(),
            issuer_principal_id: "principal".into(),
            credential_id: "reader-credential".into(),
            principal: PrincipalInputDto {
                id: "reader".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Grace".to_owned()),
            },
            membership: MembershipInputDto {
                id: "reader-membership".into(),
                principal_id: "reader".into(),
                organization_id: "organization".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway".into(),
            issued_at: 60,
            expires_at: None,
            grants: vec![grant("machines.read")],
        })
        .unwrap();
    Arc::new(store)
}

pub(crate) async fn asked(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> ResponseFrame {
    let frame = RequestFrame {
        kind: "req".into(),
        id: "group".into(),
        method: method.into(),
        params,
    };
    let OutgoingMessage::Response(response) = socket_dispatch(state, session, frame).await else {
        panic!("response expected")
    };
    response
}

pub(crate) async fn call(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> Result<Value, (String, Option<Value>)> {
    let response = asked(state, session, method, params).await;
    if response.ok {
        Ok(response.payload.unwrap())
    } else {
        let error = response.error.unwrap();
        Err((error.code, error.details))
    }
}

struct OwnsNothing;
impl GroupResources for OwnsNothing {
    fn keeps(&self, _: &Owner) -> Result<Option<GroupRefusal>, AccessError> {
        Ok(None)
    }
}

pub(crate) fn owning_nothing() -> OwnerWorkStores {
    let nothing = || WorkStore::Open(Arc::new(OwnsNothing));
    OwnerWorkStores {
        conversations: nothing(),
        channels: nothing(),
        issues: nothing(),
        profiles: nothing(),
        artifacts: nothing(),
    }
}

struct Documents(Option<crate::live_docs::DocHub>);
impl WhoReaches for Documents {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}

pub(crate) fn with_people_area(
    state: ProductRouteState,
    roster: Option<Roster>,
) -> ProductRouteState {
    let groups = state.accounts.groups.clone().unwrap();
    let people = state.accounts.people.clone().unwrap();
    let owners = OwnersArea {
        groups: groups.clone(),
    };
    let groups = GroupsArea {
        groups,
        owned_work: owning_nothing(),
        people: people.clone(),
        clock: state.clock.clone(),
        reaches: Arc::new(Documents(state.live_docs.clone())),
    };
    let people = PeopleArea {
        names: people,
        roster,
        clock: state.clock.clone(),
    };
    let routes = groups.routes().join(owners.routes()).join(people.routes());
    state.with_areas(routes)
}

pub(crate) async fn session(
    role: MembershipRole,
    store: Arc<LocalCredentialStore>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, session) = session_without_areas(role, store).await;
    (with_people_area(state, None), session)
}

pub(crate) async fn session_without_areas(
    role: MembershipRole,
    store: Arc<LocalCredentialStore>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        role,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&["machines.read", "agents.read", "credential.manage"]),
    );
    let state = state
        .with_groups(store.clone(), store.clone())
        .with_people(store);
    let session = AuthenticateSession {
        policy: state.policy.as_ref(),
        verifier: state.verifier.as_ref(),
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(
        &CredentialEvidence::new(b"secret".to_vec()).unwrap(),
        state.audience(),
    )
    .await
    .unwrap();
    (state, session)
}

pub(crate) fn code(answer: Result<Value, (String, Option<Value>)>) -> String {
    answer.expect_err("refused").0
}

#[tokio::test]
async fn an_admin_changes_groups_and_every_rule_reaches_the_wire() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let listed = call(&state, &session, "group.list", json!({}))
        .await
        .unwrap();
    let root = listed["groups"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(listed["groups"][0]["parentId"], Value::Null);
    let revision = listed["revision"].as_u64().unwrap();

    let made = call(
        &state,
        &session,
        "group.create",
        json!({"revision": revision, "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let design = made["groupId"].as_str().unwrap().to_owned();
    assert_eq!(made["revision"], revision + 1);
    let (code_now, details) = call(
        &state,
        &session,
        "group.rename",
        json!({"revision": revision, "groupId": design, "name": "Research"}),
    )
    .await
    .unwrap_err();
    assert_eq!(code_now, "revision_conflict");
    assert_eq!(details.unwrap()["revision"], revision + 1);

    let revision = revision + 1;
    let web = call(
        &state,
        &session,
        "group.create",
        json!({"revision": revision, "parentId": design, "name": "Web"}),
    )
    .await
    .unwrap();
    let revision = web["revision"].as_u64().unwrap();
    let web = web["groupId"].as_str().unwrap().to_owned();
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "group.delete",
                json!({"revision": revision, "groupId": design})
            )
            .await
        ),
        "group_has_children"
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "group.move",
                json!({"revision": revision, "groupId": design, "parentId": web})
            )
            .await
        ),
        "group_cycle"
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "group.delete",
                json!({"revision": revision, "groupId": root})
            )
            .await
        ),
        "group_root_fixed"
    );
    for method in ["group.addMember", "group.removeMember"] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    method,
                    json!({"revision": revision, "groupId": root, "membershipId": "reader-membership"})
                )
                .await
            ),
            "group_root_fixed",
            "{method} on the root, which holds every person"
        );
    }
    let joined = call(
        &state,
        &session,
        "group.addMember",
        json!({"revision": revision, "groupId": web, "membershipId": "membership"}),
    )
    .await
    .expect("an admin puts themselves in a group");
    let added = call(
        &state,
        &session,
        "group.addMember",
        json!({"revision": joined["revision"], "groupId": web, "membershipId": "reader-membership"}),
    )
    .await
    .unwrap();
    let listed = call(&state, &session, "group.list", Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["revision"], added["revision"]);
    let web_view = listed["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == web.as_str())
        .unwrap();
    assert_eq!(web_view["memberCount"], 2);
    let members = call(&state, &session, "group.members", json!({"groupId": web}))
        .await
        .unwrap();
    assert_eq!(
        members["members"],
        json!([
            {"membershipId": "membership", "principalId": "principal", "displayName": "Ada"},
            {"membershipId": "reader-membership", "principalId": "reader", "displayName": "Grace"}
        ])
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "group.members",
                json!({"groupId": "group-gone"})
            )
            .await
        ),
        "group_not_found"
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "group.create",
                json!({"revision": 1, "parentId": root, "name": " padded"})
            )
            .await
        ),
        "invalid_request"
    );
}

#[tokio::test]
async fn a_member_is_forbidden_every_group_method() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Member, registry(&directory)).await;
    for method in [
        "group.list",
        "group.members",
        "group.create",
        "group.rename",
        "group.move",
        "group.delete",
        "group.addMember",
        "group.removeMember",
    ] {
        assert_eq!(
            nessa_protocol::product::generated::action_for_method(method),
            Some("group.manage")
        );
        assert_eq!(
            code(call(&state, &session, method, json!({})).await),
            "forbidden",
            "{method}"
        );
    }
}

/// The largest list and the largest member page the registry can hold each
/// fit one frame, with ids at their longest and every byte escaped.
#[test]
fn the_largest_answers_fit_one_frame() {
    use nessa_auth::domain::{MAX_GROUP_NAME_CHARS, MAX_IDENTIFIER_BYTES};
    use nessa_protocol::product::generated::MAX_PAYLOAD_BYTES;
    let escaped = "\\".repeat(MAX_IDENTIFIER_BYTES);
    let list = GroupListResult {
        revision: 9_007_199_254_740_991,
        groups: (0..64)
            .map(|_| GroupView {
                id: format!("group-{}", Uuid::nil().simple()),
                parent_id: Some(format!("group-{}", Uuid::nil().simple())),
                name: "\"".repeat(MAX_GROUP_NAME_CHARS),
                member_count: 32,
            })
            .collect(),
    };
    let page = GroupMembersResult {
        revision: 9_007_199_254_740_991,
        group_id: escaped.clone(),
        members: (0..32)
            .map(|_| GroupMemberView {
                membership_id: escaped.clone(),
                principal_id: escaped.clone(),
                display_name: Some("\u{1F600}".repeat(64)),
            })
            .collect(),
    };
    // Room is left for the response envelope and the longest request id.
    let budget = MAX_PAYLOAD_BYTES as usize - 1024;
    for bytes in [
        serde_json::to_vec(&list).unwrap().len(),
        serde_json::to_vec(&page).unwrap().len(),
    ] {
        assert!(bytes < budget, "{bytes}");
    }
}

struct CountedAdmission(std::sync::atomic::AtomicUsize);

impl nessa_auth::application::ports::AccessAdmission for CountedAdmission {
    fn hold<'a>(
        &'a self,
        _: &'a nessa_auth::domain::CredentialId,
    ) -> nessa_auth::application::ports::PortFuture<'a, nessa_auth::application::ports::AccessHold>
    {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Box::pin(async { Err(nessa_auth::application::ports::AccessError::Unavailable) })
    }
}

/// A share change is decided by the caller's memberships (the owner a team
/// they are in), whatever its subject, so it holds the registry's admission
/// before anything else: a membership change waits until it is written.
#[tokio::test]
async fn every_share_change_holds_the_registry_admission_first() {
    let directory = tempfile::tempdir().unwrap();
    let store = registry(&directory);
    let admission = Arc::new(CountedAdmission(Default::default()));
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = super::socket::route_fixture::snapshot_with(
        MembershipRole::Admin,
        nessa_auth::domain::MembershipStatus::Active,
        &nessa_types::permissions::work_and(&[]),
    );
    let state = state.with_groups(store, admission.clone());
    let signed_in = AuthenticateSession {
        policy: state.policy.as_ref(),
        verifier: state.verifier.as_ref(),
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(
        &CredentialEvidence::new(b"secret".to_vec()).unwrap(),
        state.audience(),
    )
    .await
    .unwrap();
    for (method, subject) in [
        ("share.grant", json_subject("person", "reader")),
        ("share.revoke", json_subject("person", "reader")),
        ("share.grant", json_subject("group", "team")),
    ] {
        let mut params = serde_json::json!({
            "requestId": "r",
            "resource": {"kind": "conversation", "id": "c"},
            "subject": subject,
        });
        if method == "share.grant" {
            params["access"] = "read".into();
        }
        assert_eq!(
            code(call(&state, &signed_in, method, params).await),
            "share_store_unavailable"
        );
    }
    assert_eq!(
        admission.0.load(std::sync::atomic::Ordering::SeqCst),
        3,
        "a share change asked nothing of the registry's admission"
    );
}

fn json_subject(kind: &str, id: &str) -> Value {
    serde_json::json!({"kind": kind, "id": id})
}

#[tokio::test]
async fn spec_livedoc_015_a_group_change_asks_again() {
    use crate::live_docs::{DocHub, DocOwner};
    use nessa_auth::domain::AppNamespace;
    use nessa_docs::application::{AccessAsk, DocPorts, LiveDocs};
    use nessa_docs::domain::{DocId, PersonId};
    use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session_without_areas(MembershipRole::Admin, registry(&directory)).await;
    let (doc, person) = (DocId::new("doc"), PersonId::new("principal"));
    let (versions, access) = (MemoryVersions::new(200), MemoryAccess::default());
    versions.publish(&doc, "plan");
    access.allow(&doc, &person, Some(AccessAsk::Write));
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(nessa_docs::infrastructure::YrsMerge),
        log: Arc::new(MemoryDocLog::default()),
        versions: Arc::new(versions),
        access: Arc::new(access.clone()),
        clock: Arc::new(ManualClock::default()),
        document_bytes: 1024,
    }));
    let state = with_people_area(state.with_live_docs(DocHub::new(docs, None)), None);
    let (desk, mut signals) = state.live_docs.as_ref().unwrap().connect(DocOwner {
        organization: session.context().organization_id().clone(),
        principal: session.context().principal_id().clone(),
        app: AppNamespace::DEFAULT,
        surface: "desktop".into(),
    });
    let joined = desk.join("doc", None).await.unwrap();
    access.allow(&doc, &person, None);
    let listed = call(&state, &session, "group.list", json!({}));
    let listed = listed.await.unwrap();
    let made = json!({
        "revision": listed["revision"],
        "parentId": listed["groups"][0]["id"],
        "name": "Design",
    });
    call(&state, &session, "group.create", made).await.unwrap();
    let told = signals.recv().await.unwrap();
    assert_eq!(told.name, "doc.ended");
    assert_eq!(told.payload["liveId"], joined.live_id.as_str());
    assert_eq!(told.payload["reason"], "access_ended");
}
