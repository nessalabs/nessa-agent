use super::groups::{call, code, registry, with_people_area};
use super::socket::route_fixture::{fixture, snapshot_with};
use super::state::ProductRouteState;
use nessa_auth::application::ports::CredentialEvidence;
use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
use nessa_auth::domain::{MembershipRole, MembershipStatus};
use serde_json::{json, Value};

/// An admin's session that may also write conversations, as a window's does.
async fn session(
    file: std::sync::Arc<nessa_auth_adapters::local::RegistryFile>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::owner(),
    );
    let sign_in = std::sync::Arc::new(nessa_auth_adapters::local::SignInStore::new(
        std::sync::Arc::clone(&file),
    ));
    let groups = std::sync::Arc::new(nessa_auth_adapters::local::GroupStore::new(
        std::sync::Arc::clone(&file),
    ));
    let people = std::sync::Arc::new(nessa_auth_adapters::local::PeopleStore::new(file));
    let state = state
        .with_groups(groups.clone(), sign_in)
        .with_people(people);
    let mut state = with_people_area(state, None);
    state.reads.conversation_access = Some(std::sync::Arc::new(
        nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(groups),
    ));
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

#[tokio::test]
async fn the_caller_is_offered_themself_and_the_groups_they_reach() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(registry(&directory)).await;
    let listed = call(&state, &session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    let revision = listed["revision"].as_u64().unwrap();
    let design = call(
        &state,
        &session,
        "groups.create",
        json!({"ifRevision": revision, "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let added = call(
        &state,
        &session,
        "groups.addMember",
        json!({
            "ifRevision": design["revision"],
            "groupId": design["groupId"],
            "membershipId": "reader-membership",
        }),
    )
    .await
    .unwrap();

    let choices = call(&state, &session, "owners.list", Value::Null)
        .await
        .unwrap();
    assert_eq!(choices["revision"], added["revision"]);
    assert_eq!(
        choices["items"],
        json!([
            {"owner": {"kind": "person", "id": "principal"}, "name": null, "people": 1},
            {"owner": {"kind": "group", "id": root}, "name": "Everyone", "people": 2},
        ]),
        "the admin is in no group but the root, so Design is not theirs to give to"
    );

    let everyone = call(
        &state,
        &session,
        "owners.listPeople",
        json!({"owner": {"kind": "group", "id": root}}),
    )
    .await
    .unwrap();
    assert_eq!(
        everyone,
        json!({
            "items": [
                {"principalId": "principal", "displayName": "Ada", "you": true},
                {"principalId": "reader", "displayName": "Grace", "you": false},
            ],
            "complete": true,
        })
    );
    let yours = call(
        &state,
        &session,
        "owners.listPeople",
        json!({"owner": {"kind": "person", "id": "principal"}}),
    )
    .await
    .unwrap();
    assert_eq!(
        yours["items"],
        json!([{"principalId": "principal", "displayName": "Ada", "you": true}])
    );

    for owner in [
        json!({"kind": "group", "id": design["groupId"]}),
        json!({"kind": "person", "id": "reader"}),
    ] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "owners.listPeople",
                    json!({ "owner": owner })
                )
                .await
            ),
            "not_allowed",
            "{owner} is not an owner the caller is in"
        );
    }
    assert_eq!(
        code(call(&state, &session, "owners.list", json!({"extra": 1})).await),
        "invalid_request"
    );
    assert_eq!(
        code(call(&state, &session, "owners.listPeople", json!({})).await),
        "invalid_request"
    );
}

struct Refuses;

impl crate::conversation::application::ConversationAccessPolicyEvaluator for Refuses {
    fn evaluate(
        &self,
        _: &crate::conversation::application::AccessAsk<'_>,
    ) -> crate::conversation::application::AccessDecision {
        crate::conversation::application::AccessDecision::Deny(
            crate::conversation::application::AccessDenial::NotPermitted,
        )
    }
}

#[tokio::test]
async fn who_reaches_an_owner_is_the_access_policys_to_show() {
    let directory = tempfile::tempdir().unwrap();
    let (mut state, session) = session(registry(&directory)).await;
    let root = call(&state, &session, "groups.list", json!({}))
        .await
        .unwrap()["items"][0]["groupId"]
        .as_str()
        .unwrap()
        .to_owned();
    state.reads.conversation_access = Some(std::sync::Arc::new(Refuses));
    for owner in [
        json!({"kind": "group", "id": root}),
        json!({"kind": "person", "id": "principal"}),
    ] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "owners.listPeople",
                    json!({ "owner": owner })
                )
                .await
            ),
            "not_allowed",
            "{owner} is reached through the closure, but the policy refuses it"
        );
    }
    state.reads.conversation_access = None;
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "owners.listPeople",
                json!({"owner": {"kind": "group", "id": root}})
            )
            .await
        ),
        "unavailable"
    );
}
