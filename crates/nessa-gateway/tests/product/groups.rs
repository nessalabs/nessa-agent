use super::socket::{
    dispatch as socket_dispatch,
    route_fixture::{fixture, snapshot_with},
};
use super::state::ProductRouteState;
use nessa_auth::application::credential_admin::{CredentialIssuePurpose, IssueCredentialRequest};
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::application::group_admin::{GroupResources, OwnerWorkStores, WorkStore};
use nessa_auth::application::ports::{AccessError, CredentialEvidence};
use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
use nessa_auth::domain::{GroupRefusal, MembershipRole, MembershipStatus, Owner};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::{BootstrapRequest, GroupStore, PeopleStore, RegistryFile, SignInStore};
use nessa_contract_people::shapes::{
    GroupMemberView, GroupView, GroupsListMembersResult, GroupsListResult,
};
use nessa_gateway_people::{GroupsArea, OwnersArea, PeopleArea, Roster, WhoReaches};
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
pub(crate) fn registry(directory: &tempfile::TempDir) -> Arc<RegistryFile> {
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&auth).unwrap();
    let file = Arc::new(
        RegistryFile::open(
            &auth,
            "credentials.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let store = SignInStore::new(Arc::clone(&file));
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
            grants: vec![grant("organization.manage")],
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
    file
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

struct NoDocuments;
impl WhoReaches for NoDocuments {
    fn may_have_changed(&self) {}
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
        reaches: Arc::new(NoDocuments),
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
    file: Arc<RegistryFile>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, session) = session_without_areas(role, file).await;
    (with_people_area(state, None), session)
}

pub(crate) async fn session_without_areas(
    role: MembershipRole,
    file: Arc<RegistryFile>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        role,
        MembershipStatus::Active,
        &nessa_types::permissions::owner(),
    );
    let sign_in = Arc::new(SignInStore::new(Arc::clone(&file)));
    let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
    let people = Arc::new(PeopleStore::new(file));
    let state = state
        .with_groups(groups, sign_in)
        .with_people(people);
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
    let listed = call(&state, &session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    assert_eq!(listed["items"][0]["parentId"], Value::Null);
    let revision = listed["revision"].as_u64().unwrap();

    let made = call(
        &state,
        &session,
        "groups.create",
        json!({"ifRevision": revision, "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let design = made["groupId"].as_str().unwrap().to_owned();
    assert_eq!(made["revision"], revision + 1);
    let (code_now, details) = call(
        &state,
        &session,
        "groups.rename",
        json!({"ifRevision": revision, "groupId": design, "name": "Research"}),
    )
    .await
    .unwrap_err();
    assert_eq!(code_now, "revision_moved");
    assert_eq!(details.unwrap()["revision"], revision + 1);

    let revision = revision + 1;
    let web = call(
        &state,
        &session,
        "groups.create",
        json!({"ifRevision": revision, "parentId": design, "name": "Web"}),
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
                "groups.delete",
                json!({"ifRevision": revision, "groupId": design})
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
                "groups.move",
                json!({"ifRevision": revision, "groupId": design, "parentId": web})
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
                "groups.delete",
                json!({"ifRevision": revision, "groupId": root})
            )
            .await
        ),
        "group_root_fixed"
    );
    for method in ["groups.addMember", "groups.removeMember"] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    method,
                    json!({"ifRevision": revision, "groupId": root, "membershipId": "reader-membership"})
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
        "groups.addMember",
        json!({"ifRevision": revision, "groupId": web, "membershipId": "membership"}),
    )
    .await
    .expect("an admin puts themselves in a group");
    let added = call(
        &state,
        &session,
        "groups.addMember",
        json!({"ifRevision": joined["revision"], "groupId": web, "membershipId": "reader-membership"}),
    )
    .await
    .unwrap();
    let listed = call(&state, &session, "groups.list", Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["revision"], added["revision"]);
    let web_view = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["groupId"] == web.as_str())
        .unwrap();
    assert_eq!(web_view["memberCount"], 2);
    let members = call(
        &state,
        &session,
        "groups.listMembers",
        json!({"groupId": web}),
    )
    .await
    .unwrap();
    assert_eq!(
        members["items"],
        json!([
            {"membershipId": "membership", "principalId": "principal", "role": "admin", "displayName": "Ada"},
            {"membershipId": "reader-membership", "principalId": "reader", "role": "member", "displayName": "Grace"}
        ])
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "groups.listMembers",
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
                "groups.create",
                json!({"ifRevision": 1, "parentId": root, "name": " padded"})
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
        "groups.list",
        "groups.listMembers",
        "groups.create",
        "groups.rename",
        "groups.move",
        "groups.delete",
        "groups.addMember",
        "groups.removeMember",
    ] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("organization.manage")
        );
        assert_eq!(
            code(call(&state, &session, method, json!({})).await),
            "not_allowed",
            "{method}"
        );
    }
}

/// The largest list and the largest member page the registry can hold each
/// fit one frame, with ids at their longest and every byte escaped.
#[test]
fn the_largest_answers_fit_one_frame() {
    use nessa_auth::domain::{MAX_GROUP_NAME_CHARS, MAX_IDENTIFIER_BYTES};
    use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
    let escaped = "\\".repeat(MAX_IDENTIFIER_BYTES);
    let list = GroupsListResult {
        revision: 9_007_199_254_740_991,
        items: (0..64)
            .map(|_| GroupView {
                group_id: format!("group-{}", Uuid::nil().simple()),
                parent_id: Some(format!("group-{}", Uuid::nil().simple())),
                name: "\"".repeat(MAX_GROUP_NAME_CHARS),
                member_count: 32,
            })
            .collect(),
    };
    let page = GroupsListMembersResult {
        revision: 9_007_199_254_740_991,
        group_id: escaped.clone(),
        items: (0..32)
            .map(|_| GroupMemberView {
                membership_id: escaped.clone(),
                principal_id: escaped.clone(),
                role: nessa_contract_people::shapes::MembershipRole::Member,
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
