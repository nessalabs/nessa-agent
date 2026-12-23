//! `owner.choices` and `owner.people` against a real registry: the caller
//! first, then each group their closure reaches, and people only for an
//! owner listed.
use super::super::groups::{call, code, registry};
use super::super::socket::route_fixture::{fixture, snapshot_with};
use super::*;
use nessa_auth::application::ports::CredentialEvidence;
use nessa_auth::application::session::AuthenticateSession;
use nessa_auth::domain::{MembershipRole, MembershipStatus};
use serde_json::Value;

/// An admin's session that may also write conversations, as a window's does.
async fn session(
    store: std::sync::Arc<nessa_auth::adapters::local::LocalCredentialStore>,
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&["machines.read", "agents.read", "credential.manage"]),
    );
    let mut state = state
        .with_groups(store.clone(), store.clone())
        .with_people(store.clone());
    state = crate::product::groups::with_groups_area(state);
    state.reads.conversation_access = Some(std::sync::Arc::new(
        nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(store),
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
    let listed = call(&state, &session, "group.list", json!({}))
        .await
        .unwrap();
    let root = listed["groups"][0]["id"].as_str().unwrap().to_owned();
    let revision = listed["revision"].as_u64().unwrap();
    let design = call(
        &state,
        &session,
        "group.create",
        json!({"revision": revision, "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let added = call(
        &state,
        &session,
        "group.addMember",
        json!({
            "revision": design["revision"],
            "groupId": design["groupId"],
            "membershipId": "reader-membership",
        }),
    )
    .await
    .unwrap();

    let choices = call(&state, &session, "owner.choices", Value::Null)
        .await
        .unwrap();
    assert_eq!(choices["revision"], added["revision"]);
    assert_eq!(
        choices["owners"],
        json!([
            {"owner": {"kind": "person", "id": "principal"}, "name": null, "people": 1},
            {"owner": {"kind": "group", "id": root}, "name": "Everyone", "people": 2},
        ]),
        "the admin is in no group but the root, so Design is not theirs to give to"
    );

    let everyone = call(
        &state,
        &session,
        "owner.people",
        json!({"owner": {"kind": "group", "id": root}}),
    )
    .await
    .unwrap();
    assert_eq!(
        everyone,
        json!({
            "people": [
                {"principalId": "principal", "displayName": "Ada", "you": true},
                {"principalId": "reader", "displayName": "Grace", "you": false},
            ],
            "complete": true,
        })
    );
    let yours = call(
        &state,
        &session,
        "owner.people",
        json!({"owner": {"kind": "person", "id": "principal"}}),
    )
    .await
    .unwrap();
    assert_eq!(
        yours["people"],
        json!([{"principalId": "principal", "displayName": "Ada", "you": true}])
    );

    for owner in [
        json!({"kind": "group", "id": design["groupId"]}),
        json!({"kind": "person", "id": "reader"}),
    ] {
        assert_eq!(
            code(call(&state, &session, "owner.people", json!({ "owner": owner })).await),
            "forbidden",
            "{owner} is not an owner the caller is in"
        );
    }
    assert_eq!(
        code(call(&state, &session, "owner.choices", json!({"extra": 1})).await),
        "invalid_request"
    );
    assert_eq!(
        code(call(&state, &session, "owner.people", json!({})).await),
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
    let root = call(&state, &session, "group.list", json!({}))
        .await
        .unwrap()["groups"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    state.reads.conversation_access = Some(std::sync::Arc::new(Refuses));
    for owner in [
        json!({"kind": "group", "id": root}),
        json!({"kind": "person", "id": "principal"}),
    ] {
        assert_eq!(
            code(call(&state, &session, "owner.people", json!({ "owner": owner })).await),
            "forbidden",
            "{owner} is reached through the closure, but the policy refuses it"
        );
    }
    state.reads.conversation_access = None;
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "owner.people",
                json!({"owner": {"kind": "group", "id": root}})
            )
            .await
        ),
        "temporarily_unavailable"
    );
}

#[test]
fn the_largest_people_and_team_pages_fit_one_frame() {
    use nessa_protocol::product::generated::{
        OwnerPeopleResult, OwnerPerson, ShareCandidateTeam, ShareCandidatesResult,
    };
    use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
    let escaped = "\\".repeat(256);
    let person = || OwnerPerson {
        principal_id: escaped.clone(),
        display_name: Some("\u{1F600}".repeat(64)),
        you: false,
    };
    let team = || ShareCandidateTeam {
        id: escaped.clone(),
        name: "\u{1F600}".repeat(64),
        people: u64::MAX,
    };
    let (people, complete) =
        super::within_frame((0..300).map(|_| person()).collect(), 128, super::FRAME_ROOM);
    assert!(!complete);
    assert!(!people.is_empty());
    let page = OwnerPeopleResult { people, complete };
    assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_PAYLOAD_BYTES as usize - 900);
    let (teams, _) = super::within_frame(
        (0..300).map(|_| team()).collect(),
        256,
        super::FRAME_ROOM / 2,
    );
    let room = super::FRAME_ROOM - serde_json::to_vec(&teams).unwrap().len();
    let (people, _) = super::within_frame((0..300).map(|_| person()).collect(), 128, room);
    let page = ShareCandidatesResult {
        people,
        teams,
        complete: false,
    };
    assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_PAYLOAD_BYTES as usize - 900);
    let (all, complete) = super::within_frame(vec![1_u8; 3], 128, super::FRAME_ROOM);
    assert_eq!((all.len(), complete), (3, true));
}
