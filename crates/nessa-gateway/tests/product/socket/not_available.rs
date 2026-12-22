use super::*;

fn library_and_docs() -> Vec<(&'static str, Value)> {
    vec![
        (
            "artifact.create",
            json!({"requestId": "request-1", "name": "notes.md", "place": {}}),
        ),
        (
            "artifact.rename",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "expectedChange": 1, "name": "notes.md"}),
        ),
        (
            "artifact.move",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "place": {}}),
        ),
        (
            "artifact.delete",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001"}),
        ),
        (
            "artifact.chats",
            json!({"artifactId": "00000000000000000000000000000001"}),
        ),
        (
            "artifact.link",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "conversationId": "00000000-0000-4000-8000-000000000001"}),
        ),
        (
            "artifact.unlink",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "conversationId": "00000000-0000-4000-8000-000000000001"}),
        ),
        (
            "artifact.subscribe",
            json!({"artifactId": "00000000000000000000000000000001"}),
        ),
        (
            "artifact.unsubscribe",
            json!({"subscriptionId": "sample-1"}),
        ),
        ("folder.list", json!({})),
        (
            "folder.create",
            json!({"requestId": "request-1", "name": "notes.md", "place": {}}),
        ),
        (
            "folder.rename",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001", "expectedChange": 1, "name": "notes.md"}),
        ),
        (
            "folder.move",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001", "place": {}}),
        ),
        (
            "folder.delete",
            json!({"requestId": "request-1", "folderId": "00000000000000000000000000000001"}),
        ),
        (
            "doc.join",
            json!({"artifactId": "00000000000000000000000000000001"}),
        ),
        (
            "doc.part",
            json!({"liveId": "00000000000000000000000000000001", "part": 0}),
        ),
        (
            "doc.change",
            json!({"liveId": "00000000000000000000000000000001", "data": "AAAA", "piece": 0}),
        ),
        (
            "doc.presence",
            json!({"liveId": "00000000000000000000000000000001", "data": "AAAA"}),
        ),
        (
            "doc.done",
            json!({"liveId": "00000000000000000000000000000001"}),
        ),
        (
            "doc.leave",
            json!({"liveId": "00000000000000000000000000000001"}),
        ),
    ]
}

fn nessa_cloud() -> Vec<(&'static str, Value)> {
    vec![
        ("page.list", json!({})),
        (
            "page.find",
            json!({"artifactId": "00000000000000000000000000000001"}),
        ),
        (
            "page.read",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.releases",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.standing",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.saves",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.visits",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.publish",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "version": 1, "first": {"access": "public", "options": {"copies": true, "searchable": true}, "together": true, "name": "notes"}}),
        ),
        (
            "page.restore",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedChange": 1, "release": "release_00000000000000000000000000000001"}),
        ),
        (
            "page.restoreSave",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "saveId": "save_00000000000000000000000000000001", "expectedLiveChange": 1}),
        ),
        (
            "page.setAccess",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedChange": 1, "access": "public"}),
        ),
        (
            "page.setOptions",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedChange": 1, "options": {"copies": true, "searchable": true}}),
        ),
        (
            "page.setLive",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedLiveChange": 1, "together": true}),
        ),
        (
            "page.setServerUnlock",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "on": true, "confirmed": true}),
        ),
        (
            "page.takeDown",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedChange": 1}),
        ),
        (
            "page.delete",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "expectedChange": 1}),
        ),
        (
            "page.invite",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "email": "ada@example.com", "role": "build"}),
        ),
        (
            "page.setRole",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "personId": "member_00000000000000000000000000000001", "expectedPersonChange": 1, "role": "build"}),
        ),
        (
            "page.removePerson",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "personId": "member_00000000000000000000000000000001", "expectedPersonChange": 1}),
        ),
        (
            "page.publishDraft",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "artifactId": "00000000000000000000000000000001", "version": 1}),
        ),
        (
            "page.closeDraft",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001", "release": "release_00000000000000000000000000000001"}),
        ),
        (
            "page.people",
            json!({"pageId": "page_00000000000000000000000000000001"}),
        ),
        (
            "page.copy",
            json!({"requestId": "request-1", "url": "https://notes-ada.nessa.page", "place": {}}),
        ),
        (
            "page.checkOut",
            json!({"requestId": "request-1", "pageId": "page_00000000000000000000000000000001"}),
        ),
        ("copies.status", json!({})),
        ("copies.set", json!({"requestId": "request-1", "on": true})),
        (
            "copies.setArtifact",
            json!({"requestId": "request-1", "artifactId": "00000000000000000000000000000001", "copy": true}),
        ),
        ("copies.computers", json!({})),
        (
            "copies.list",
            json!({"computerId": "device_00000000000000000000000000000001"}),
        ),
        (
            "copies.find",
            json!({"artifactIds": ["00000000000000000000000000000001"]}),
        ),
        (
            "copies.read",
            json!({"computerId": "device_00000000000000000000000000000001", "artifactId": "00000000000000000000000000000001", "version": 1, "offset": 0}),
        ),
        ("accountKey.status", json!({})),
        ("accountKey.create", json!({"requestId": "request-1"})),
        (
            "accountKey.requestApproval",
            json!({"requestId": "request-1"}),
        ),
        (
            "accountKey.confirmRequest",
            json!({"requestId": "request-1", "approvalId": "sample-1", "number": "123456"}),
        ),
        (
            "accountKey.cancelRequest",
            json!({"requestId": "request-1"}),
        ),
        ("accountKey.approvals", json!({})),
        (
            "accountKey.approve",
            json!({"requestId": "request-1", "approvalId": "sample-1", "number": "123456"}),
        ),
        (
            "accountKey.deny",
            json!({"requestId": "request-1", "approvalId": "sample-1"}),
        ),
        (
            "accountKey.recover",
            json!({"requestId": "request-1", "recoveryCode": "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"}),
        ),
        ("accountKey.devices", json!({})),
        (
            "accountKey.removeDevice",
            json!({"requestId": "request-1", "deviceId": "device_00000000000000000000000000000001"}),
        ),
        (
            "accountKey.setServerAccess",
            json!({"requestId": "request-1", "on": true, "confirmed": true}),
        ),
        ("accountKey.unlocks", json!({})),
        ("nessaCloud.usage", json!({})),
    ]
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

const CONVERSATIONS: [&str; 2] = ["conversation.read", "conversation.write"];

#[tokio::test]
async fn every_unbuilt_method_answers_not_available_yet() {
    let (state, session) = signed_in(MembershipRole::Member, &CONVERSATIONS).await;
    for (method, params) in library_and_docs() {
        assert_eq!(
            answers(&state, &session, method, params).await,
            "not_available_yet",
            "{method}"
        );
    }
    let (state, session) = signed_in(MembershipRole::Admin, &["credential.manage"]).await;
    for (method, params) in nessa_cloud() {
        assert_eq!(
            answers(&state, &session, method, params).await,
            "not_available_yet",
            "{method}"
        );
    }
}

#[tokio::test]
async fn an_unbuilt_method_refuses_params_it_does_not_declare() {
    let (state, session) = signed_in(
        MembershipRole::Admin,
        &[
            "conversation.read",
            "conversation.write",
            "credential.manage",
        ],
    )
    .await;
    for (method, params) in library_and_docs().into_iter().chain(nessa_cloud()) {
        let mut params = params;
        params["undeclared"] = json!(true);
        assert_eq!(
            answers(&state, &session, method, params).await,
            "invalid_request",
            "{method}"
        );
    }
}

#[tokio::test]
async fn an_unbuilt_method_is_refused_without_its_grant_before_its_params_are_read() {
    let (member, member_session) = signed_in(
        MembershipRole::Member,
        &[
            "server.read",
            "conversation.read",
            "conversation.write",
            "credential.manage",
        ],
    )
    .await;
    let (ungranted, ungranted_session) = signed_in(MembershipRole::Admin, &["server.read"]).await;
    for (method, _) in nessa_cloud() {
        assert_eq!(
            answers(&member, &member_session, method, json!("params")).await,
            "forbidden",
            "{method}"
        );
        assert_eq!(
            answers(&ungranted, &ungranted_session, method, json!("params")).await,
            "forbidden",
            "{method}"
        );
    }
    for (method, _) in library_and_docs() {
        assert_eq!(
            answers(&ungranted, &ungranted_session, method, json!("params")).await,
            "forbidden",
            "{method}"
        );
    }
}

#[tokio::test]
async fn a_paired_device_cannot_reach_the_library_or_live_docs() {
    let (state, session) = signed_in(MembershipRole::Member, &CONVERSATIONS).await;
    let state = state.with_passive_read(
        Arc::new(RecordBinding),
        repository_of(vec![]),
        Arc::new(GrantedConversation(String::new())),
        conversation_support::access_policy(),
    );
    for (method, params) in library_and_docs() {
        assert_eq!(
            answers(&state, &session, method, params).await,
            "forbidden",
            "{method}"
        );
    }
}

#[tokio::test]
async fn copies_find_takes_at_most_its_page_of_artifacts() {
    let (state, session) = signed_in(MembershipRole::Admin, &["credential.manage"]).await;
    let artifacts = |count: usize| json!({"artifactIds": (0..count).map(|id| format!("{id:032x}")).collect::<Vec<_>>()});
    for (count, code) in [
        (0, "invalid_request"),
        (1, "not_available_yet"),
        (100, "not_available_yet"),
        (101, "invalid_request"),
    ] {
        assert_eq!(
            answers(&state, &session, "copies.find", artifacts(count)).await,
            code,
            "{count}"
        );
    }
}
