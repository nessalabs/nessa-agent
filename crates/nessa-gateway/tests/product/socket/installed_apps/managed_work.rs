use super::*;
use crate::product::chat_access::tests::with_sessions_area;

const MISSING: &str = "iss_00000000000000000000000000000000";

async fn signed_in(gateway: &Gateway) -> (Board, TestPeer) {
    let mut board = with_a_board(gateway, gateway.started_unchecked()).await;
    board.state = with_sessions_area(&board.state);
    let (peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    (board, peer)
}

async fn done(peer: &mut TestPeer, method: &str, params: Value) -> Value {
    let answered = asked_of(peer, method, method, params).await;
    assert_eq!(answered["ok"], true, "{method}: {answered}");
    answered["payload"].clone()
}

async fn refused(peer: &mut TestPeer, method: &str, params: Value) -> Value {
    let answered = asked_of(peer, method, method, params).await;
    assert_eq!(answered["ok"], false, "{method}: {answered}");
    answered["error"].clone()
}

#[tokio::test]
async fn spec_manage_004_only_its_own_project() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let own = done(&mut peer, "issues.get", json!({ "issueId": board.in_own })).await;
    let revision = own["issue"]["revision"].clone();
    let edit = |issue: &str| json!({ "issueId": issue, "ifRevision": revision, "title": "Mine" });
    let edited = done(&mut peer, "issues.update", edit(&board.in_own)).await;
    assert_eq!(edited["issue"]["title"], "Mine");
    let say = |issue: &str| json!({ "requestId": "say", "issueId": issue, "body": "Seen" });
    done(&mut peer, "issues.addComment", say(&board.in_own)).await;
    done(
        &mut peer,
        "issues.getText",
        json!({ "issueId": board.in_own }),
    )
    .await;
    for (method, params) in [
        ("issues.update", edit(&board.in_another)),
        ("issues.addComment", say(&board.in_another)),
        ("issues.getText", json!({ "issueId": board.in_another })),
        (
            "issues.listChildren",
            json!({ "parentIssueId": board.in_another }),
        ),
        (
            "issues.update",
            json!({
                "issueId": board.in_own,
                "ifRevision": edited["issue"]["revision"],
                "parentIssueId": board.in_another
            }),
        ),
    ] {
        let refused = refused(&mut peer, method, params).await;
        assert_eq!(refused["code"], "not_allowed", "{method}: {refused}");
        assert_eq!(refused["applied"], "no", "{method}: {refused}");
    }
}

#[tokio::test]
async fn spec_manage_004_everywhere_reaches_the_whole_board() {
    let gateway = with_an_app_that(PluginRight::IssuesChangeEverywhere).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let say = json!({ "requestId": "say", "issueId": board.in_another, "body": "Seen" });
    done(&mut peer, "issues.addComment", say).await;
}

#[tokio::test]
async fn spec_manage_006_only_a_chat_it_may_send_to() {
    let gateway =
        with_an_app_given(PluginRight::IssuesChange, &[PluginRight::SessionsChange]).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let chat = json!({ "sessionId": OWN_CHAT, "requestId": "c", "projectId": board.own });
    done(&mut peer, "sessions.create", chat).await;
    let read = done(&mut peer, "issues.get", json!({ "issueId": board.in_own })).await;
    let named = |chat: Value| {
        json!({
            "issueId": board.in_own, "ifRevision": read["issue"]["revision"], "sessionId": chat
        })
    };
    let other = refused(&mut peer, "issues.setLead", named(json!(PERSONS_CHAT))).await;
    assert_eq!(other["code"], "session_not_found", "{other}");
    let led = done(&mut peer, "issues.setLead", named(json!(OWN_CHAT))).await;
    assert_eq!(led["issue"]["lead"]["sessionId"], OWN_CHAT);
}

#[tokio::test]
async fn spec_manage_007_a_refusal_names_the_missing_right() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let everywhere = json!({ "missing": "issues.change.everywhere" });
    for issue in [board.in_another.as_str(), MISSING] {
        let params = json!({ "issueId": issue, "ifRevision": 1, "title": "Mine" });
        let refused = refused(&mut peer, "issues.update", params).await;
        assert_eq!(refused["code"], "not_allowed", "{refused}");
        assert_eq!(refused["details"], everywhere, "{refused}");
    }
    let sends = json!({ "missing": "sessions.change" });
    for chat in [OWN_CHAT, NO_CHAT] {
        let params = json!({
            "issueId": board.in_own, "ifRevision": 1, "sessionId": chat, "helping": true
        });
        let refused = refused(&mut peer, "issues.setHelper", params).await;
        assert_eq!(refused["details"], sends, "{refused}");
    }
    for (method, params) in [
        ("sessions.rename", json!({ "sessionId": OWN_CHAT })),
        ("sessions.follow", json!({ "followId": "f", "sessionId": OWN_CHAT })),
    ] {
        let refused = refused(&mut peer, method, params).await;
        assert_eq!(refused["code"], "not_allowed", "{method}: {refused}");
        let right = refused["details"]["missing"].as_str().unwrap_or_default();
        assert!(right.starts_with("sessions."), "{method}: {refused}");
    }
    for method in ["credentials.issue", "sessions.delete", "issues.getGithub"] {
        let refused = refused(&mut peer, method, json!({})).await;
        assert_eq!(refused["code"], "not_allowed", "{method}: {refused}");
        assert_eq!(refused["details"], json!({ "closed": true }), "{method}");
    }
}

#[tokio::test]
async fn spec_manage_007_it_names_only_a_right_that_would_help() {
    let more = &[PluginRight::IssuesChangeEverywhere, PluginRight::SessionsChange];
    let gateway = with_an_app_given(PluginRight::ProjectsChangeEverywhere, more).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let start = json!({
        "requestId": "s", "projectId": board.another, "title": "Lead it", "startLead": {}
    });
    let refused_start = refused(&mut peer, "issues.create", start).await;
    assert_eq!(refused_start["code"], "not_allowed", "{refused_start}");
    assert!(refused_start.get("details").is_none(), "{refused_start}");
    let made = json!({
        "requestId": "p", "name": "New", "agent": "claude", "model": "test",
        "approvalMode": "full"
    });
    let refused_project = refused(&mut peer, "projects.create", made).await;
    assert_eq!(refused_project["code"], "not_allowed", "{refused_project}");
    let missing = &refused_project["details"]["missing"];
    assert_eq!(missing, "sessions.change.everywhere", "{refused_project}");
}

#[tokio::test]
async fn spec_manage_008_a_program_asks_what_it_may_do() {
    let gateway = with_an_app_that(PluginRight::RecordsRead).await;
    let (peer, ready) = gateway.sign_in_to(gateway.started_unchecked()).await;
    let mut peer = peer;
    let now = done(&mut peer, "connection.get", json!({})).await;
    assert_eq!(now["methods"], ready["payload"]["methods"]);
    let methods = now["methods"].as_array().unwrap();
    assert!(methods.contains(&json!("records.follow")), "{methods:?}");
    assert!(methods.contains(&json!("connection.get")), "{methods:?}");
    assert!(!methods.contains(&json!("sessions.get")), "{methods:?}");
}

#[tokio::test]
async fn spec_manage_009_a_plugin_renames_and_archives_its_own_chat() {
    let gateway = with_an_app_that(PluginRight::SessionsChange).await;
    let (board, mut peer) = signed_in(&gateway).await;
    let chat = json!({ "sessionId": OWN_CHAT, "requestId": "c", "projectId": board.own });
    done(&mut peer, "sessions.create", chat).await;
    let named = |chat: &str| json!({ "sessionId": chat, "requestId": "n", "title": "Run 4" });
    done(&mut peer, "sessions.rename", named(OWN_CHAT)).await;
    let read = done(&mut peer, "sessions.get", json!({ "sessionId": OWN_CHAT })).await;
    assert!(read.to_string().contains("Run 4"), "{read}");
    for method in ["sessions.archive", "sessions.unarchive"] {
        let params = json!({ "sessionId": OWN_CHAT, "requestId": method });
        done(&mut peer, method, params).await;
    }
    for method in ["sessions.getActiveTurn", "sessions.getTranscript"] {
        done(&mut peer, method, json!({ "sessionId": OWN_CHAT })).await;
    }
    let other = refused(&mut peer, "sessions.rename", named(PERSONS_CHAT)).await;
    assert_eq!(other["code"], "session_not_found", "{other}");
}
