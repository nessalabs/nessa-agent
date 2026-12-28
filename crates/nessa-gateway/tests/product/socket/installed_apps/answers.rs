use super::managed_work::{done, refused, signed_in};
use super::*;

async fn owned(gateway: &Gateway) -> (Board, TestPeer) {
    let (board, mut peer) = signed_in(gateway).await;
    let chat = json!({ "sessionId": OWN_CHAT, "requestId": "c", "projectId": board.own });
    done(&mut peer, "sessions.create", chat).await;
    (board, peer)
}

#[tokio::test]
async fn spec_answer_006_a_program_changes_how_its_chat_runs_and_no_other() {
    let gateway = with_an_app_that(PluginRight::SessionsChange).await;
    let (_board, mut peer) = owned(&gateway).await;
    let model = |chat| json!({ "sessionId": chat, "requestId": "m", "model": "test" });
    let agent =
        |chat| json!({ "sessionId": chat, "requestId": "a", "agent": "codex", "model": "test" });
    let turn = |chat| json!({ "sessionId": chat, "requestId": "r", "turnId": "gone" });
    for (method, own) in [
        ("sessions.setModel", model(OWN_CHAT)),
        ("sessions.setAgent", agent(OWN_CHAT)),
        ("turns.remove", turn(OWN_CHAT)),
    ] {
        let answered = asked_of(&mut peer, method, method, own).await;
        let code = answered["error"]["code"].as_str().unwrap_or_default();
        assert!(
            ![
                "not_allowed",
                "session_not_found",
                "invalid_request",
                "profile_not_usable"
            ]
            .contains(&code),
            "{answered}"
        );
    }
    for (method, other) in [
        ("sessions.setModel", model(PERSONS_CHAT)),
        ("sessions.setAgent", agent(PERSONS_CHAT)),
        ("turns.remove", turn(PERSONS_CHAT)),
    ] {
        let refused = refused(&mut peer, method, other).await;
        assert_eq!(refused["code"], "session_not_found", "{method}: {refused}");
    }
}

#[tokio::test]
async fn spec_answer_005_and_006_a_missing_right_is_named() {
    let gateway = with_an_app_that(PluginRight::IssuesRead).await;
    let (_board, mut peer) = signed_in(&gateway).await;
    let turn = json!({ "followId": "f", "sessionId": OWN_CHAT, "turnId": "t" });
    let list = json!({ "followId": "l" });
    let chat = json!({ "sessionId": OWN_CHAT });
    for (method, params, missing) in [
        ("turns.followView", turn, "sessions.read"),
        ("sessions.followList", list, "sessions.read"),
        ("sessions.setModel", chat.clone(), "sessions.change"),
        ("sessions.setAgent", chat.clone(), "sessions.change"),
        ("turns.remove", chat, "sessions.change"),
    ] {
        let refused = refused(&mut peer, method, params).await;
        assert_eq!(refused["code"], "not_allowed", "{method}: {refused}");
        assert_eq!(refused["details"]["missing"], missing, "{method}");
    }
}
