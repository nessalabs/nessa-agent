use super::super::groups::tests::{call, code, registry, session};
use nessa_auth::domain::MembershipRole;
use serde_json::json;

async fn members(
    state: &super::super::state::ProductRouteState,
    session: &nessa_auth::application::session::AuthenticatedSession,
) -> (u64, serde_json::Value) {
    let listed = call(state, session, "group.list", json!({})).await.unwrap();
    let root = listed["groups"][0]["id"].as_str().unwrap().to_owned();
    let read = call(state, session, "group.members", json!({"groupId": root}))
        .await
        .unwrap();
    (read["revision"].as_u64().unwrap(), read["members"].clone())
}

#[tokio::test]
async fn an_admin_renames_anyone_at_the_revision_they_read() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let (revision, _) = members(&state, &session).await;
    let renamed = call(
        &state,
        &session,
        "person.rename",
        json!({"revision": revision, "principalId": "reader", "displayName": "Grace Hopper"}),
    )
    .await
    .unwrap();
    assert_eq!(renamed, json!({"revision": revision + 1}));
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "person.rename",
                json!({"revision": revision, "principalId": "principal", "displayName": "Ada L"}),
            )
            .await
        ),
        "revision_conflict"
    );
    call(
        &state,
        &session,
        "person.rename",
        json!({"revision": revision + 1, "principalId": "principal", "displayName": "Ada L"}),
    )
    .await
    .expect("an admin renames themselves");
    let (_, listed) = members(&state, &session).await;
    let names: Vec<_> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|member| member["displayName"].clone())
        .collect();
    assert_eq!(names, vec![json!("Ada L"), json!("Grace Hopper")]);
    for (params, refused) in [
        (
            json!({"revision": revision + 2, "principalId": "reader", "displayName": " Grace"}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "reader", "displayName": ""}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "reader", "displayName": "a".repeat(65)}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "nobody", "displayName": "Ghost"}),
            "person_not_found",
        ),
    ] {
        assert_eq!(
            code(call(&state, &session, "person.rename", params.clone()).await),
            refused,
            "{params}"
        );
    }
}

#[tokio::test]
async fn a_member_is_forbidden_to_rename_anyone_themselves_included() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Member, registry(&directory)).await;
    assert_eq!(
        nessa_protocol::product::generated::action_for_method("person.rename"),
        Some("person.manage")
    );
    for person in ["principal", "reader"] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "person.rename",
                    json!({"revision": 1, "principalId": person, "displayName": "Me"}),
                )
                .await
            ),
            "forbidden",
            "{person}"
        );
    }
}

#[tokio::test]
async fn share_candidates_carry_names_and_match_a_query_by_name() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let everyone = call(&state, &session, "share.candidates", json!({}))
        .await
        .unwrap();
    assert_eq!(
        everyone["people"],
        json!([
            {"principalId": "principal", "displayName": "Ada", "you": true},
            {"principalId": "reader", "displayName": "Grace", "you": false},
        ])
    );
    let found = call(
        &state,
        &session,
        "share.candidates",
        json!({"query": "GRA"}),
    )
    .await
    .unwrap();
    assert_eq!(
        found["people"],
        json!([{"principalId": "reader", "displayName": "Grace", "you": false}])
    );
}
