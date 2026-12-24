use super::*;

fn arranging() -> Vec<(&'static str, Value)> {
    vec![
        (
            "artifact.create",
            json!({"requestId": "request-1", "name": "notes.md", "place": {}}),
        ),
        (
            "artifact.rename",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "expectedName": "seen", "name": "notes.md"}),
        ),
        (
            "artifact.move",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "place": {}}),
        ),
        ("folder.list", json!({})),
        (
            "folder.create",
            json!({"requestId": "request-1", "name": "notes.md", "place": {}}),
        ),
        (
            "folder.rename",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001", "expectedName": "seen", "name": "notes.md"}),
        ),
        (
            "folder.move",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001", "place": {}}),
        ),
        (
            "folder.delete",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001"}),
        ),
    ]
}

fn docs() -> Vec<&'static str> {
    methods_of(&["doc"])
}

fn nessa_cloud() -> Vec<&'static str> {
    methods_of(&["nessaCloud", "nessaCloudHooks", "page", "copies", "accountKey"])
}

fn methods_of(areas: &[&str]) -> Vec<&'static str> {
    let names = ProductMethod::ALL.iter().map(|method| method.as_str());
    names
        .filter(|name| name.split_once('.').is_some_and(|(area, _)| areas.contains(&area)))
        .collect()
}

fn asked(method: &str, params: Value) -> RequestFrame {
    let mut frame = request("asked", method);
    frame.params = params;
    frame
}

async fn signed_in(
    role: MembershipRole,
    grants: &[&str],
) -> (ProductRouteState, AuthenticatedSession) {
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(role, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    (state, session)
}

async fn answers(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> String {
    code_of(dispatch(state, session, asked(method, params)).await)
}

fn conversations() -> Vec<&'static str> {
    nessa_types::permissions::person_and(&[])
}

#[tokio::test]
async fn a_cloud_or_library_method_is_refused_without_its_grant_before_its_params_are_read() {
    assert_eq!((nessa_cloud().len(), docs().len()), (59, 8));
    let owner = nessa_types::permissions::owner();
    let (member, member_session) = signed_in(MembershipRole::Member, &owner).await;
    let little = ["machines.read", "agents.read"];
    let (ungranted, ungranted_session) = signed_in(MembershipRole::Admin, &little).await;
    for method in nessa_cloud() {
        let answer = answers(&member, &member_session, method, json!("params")).await;
        assert_eq!(answer, "forbidden", "{method}");
    }
    let arranging = arranging().into_iter().map(|(method, _)| method);
    for method in nessa_cloud().into_iter().chain(docs()).chain(arranging) {
        let answer = answers(&ungranted, &ungranted_session, method, json!("params")).await;
        assert_eq!(answer, "forbidden", "{method}");
    }
}

#[tokio::test]
async fn a_page_that_becomes_an_artifact_also_needs_the_right_to_change_artifacts() {
    let manages = nessa_types::permissions::MANAGE;
    let (state, session) = signed_in(MembershipRole::Admin, &manages).await;
    for method in ["page.copy", "page.checkOut"] {
        let answer = answers(&state, &session, method, json!({})).await;
        assert_eq!(answer, "forbidden", "{method}");
    }
    assert_ne!(answers(&state, &session, "page.people", json!({})).await, "forbidden");
    let (state, session) =
        signed_in(MembershipRole::Admin, &nessa_types::permissions::owner()).await;
    for method in ["page.copy", "page.checkOut"] {
        assert_ne!(answers(&state, &session, method, json!({})).await, "forbidden", "{method}");
    }
}

#[tokio::test]
async fn a_paired_device_cannot_arrange_the_library() {
    let (state, session) = signed_in(MembershipRole::Member, &conversations()).await;
    let state = state.with_passive_read(
        Arc::new(RecordBinding),
        repository_of(vec![]),
        Arc::new(GrantedConversation(String::new())),
        conversation_support::access_policy(),
    );
    let state = crate::product::library_door::tests::with_library_areas(state);
    for (method, params) in arranging() {
        assert_eq!(
            answers(&state, &session, method, params).await,
            "forbidden",
            "{method}"
        );
    }
}
