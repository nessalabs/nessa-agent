use super::*;

async fn placed(board: &Board, project: &str) -> String {
    use crate::conversation::domain::ChannelId;
    use nessa_session_view::domain::ConversationId;
    let chat = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    board
        .channels
        .place(&chat, &ChannelId::new(project).unwrap())
        .await
        .unwrap();
    chat.to_string()
}

async fn tab_asked(peer: &mut TestPeer, params: Value) -> Value {
    asked_of(peer, "tab", "window.openTab", params).await
}

fn page() -> Value {
    json!({ "kind": "page", "url": "https://example.com/" })
}

fn chat(id: &str) -> Value {
    json!({ "kind": "session", "sessionId": id })
}

fn artifact(chat: &str) -> Value {
    json!({ "kind": "artifact", "sessionId": chat, "artifactId": "a".repeat(32) })
}

fn view() -> Value {
    json!({ "kind": "view", "at": "experiment/1", "title": "Faster start" })
}

#[tokio::test]
async fn spec_apptab_001_an_app_with_tabs_opens_a_page_and_its_own_projects_chat() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let own = placed(&board, &board.own).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    for params in [page(), chat(&own), artifact(&own), view()] {
        let answered = tab_asked(&mut peer, params).await;
        assert_eq!(
            answered["payload"],
            json!({ "opens": ["page", "session", "artifact", "view", "browser", "terminal", "artifacts"] }),
            "{answered}"
        );
    }
}

#[tokio::test]
async fn spec_apptab_001_only_an_app_that_may_change_chats_opens_their_list_or_a_new_one() {
    let bare = |kind: &str| json!({ "kind": kind });
    for (also, says) in [
        (&[][..], "not_allowed"),
        (&[PluginRight::SessionsChange][..], "answered"),
    ] {
        let gateway = with_an_app_given(PluginRight::WindowChange, also).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
        for (kind, told) in [
            ("terminal", "answered"),
            ("browser", "answered"),
            ("artifacts", "answered"),
            ("sessions", says),
            ("newSession", says),
        ] {
            let code = code_asked(&mut peer, "tab", "window.openTab", bare(kind)).await;
            assert_eq!(code, told, "{kind} {also:?}");
        }
    }
}

#[tokio::test]
async fn spec_apptab_001_another_projects_chat_and_a_missing_one_are_refused_alike() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let other = placed(&board, &board.another).await;
    let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
    let missing = uuid::Uuid::new_v4().to_string();
    let mut refused = Vec::new();
    for params in [
        chat(&other),
        chat(&missing),
        artifact(&other),
        artifact(&missing),
    ] {
        let mut answered = tab_asked(&mut peer, params).await;
        assert_eq!(
            answered["error"]["code"], "plugin_tab_not_its_own",
            "{answered}"
        );
        answered["id"] = Value::Null;
        refused.push(answered);
    }
    assert!(refused.iter().all(|answered| *answered == refused[0]));
    let records = gateway.journal.settled(5).await;
    assert_eq!(denials(&records), ["window.openTab"; 4]);
}

#[tokio::test]
async fn spec_apptab_001_an_app_without_tabs_is_told_they_are_off() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let own = placed(&board, &board.own).await;
    let other = placed(&board, &board.another).await;
    let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
    for params in [page(), chat(&own), chat(&other), artifact(&own), view()] {
        let answered = tab_asked(&mut peer, params).await;
        assert_eq!(answered["error"]["code"], "plugin_tabs_off", "{answered}");
    }
}

#[tokio::test]
async fn spec_apptab_001_an_ask_that_names_no_tab_is_invalid() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let own = placed(&board, &board.own).await;
    let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
    for params in [
        json!({}),
        json!({ "kind": "settings" }),
        json!({ "kind": "terminal", "sessionId": own }),
        json!({ "kind": "browser", "url": "https://example.com/" }),
        json!({ "kind": "newSession", "title": "One" }),
        json!({ "kind": "page" }),
        json!({ "kind": "page", "url": "file:///etc/passwd" }),
        json!({ "kind": "page", "url": "javascript:alert(1)" }),
        json!({ "kind": "page", "url": "https://ada:secret@example.com/" }),
        json!({ "kind": "page", "url": format!("https://example.com/{}", "a".repeat(8_192)) }),
        json!({ "kind": "page", "url": "https://example.com/", "sessionId": own }),
        json!({ "kind": "session", "sessionId": "not-a-chat" }),
        json!({ "kind": "session", "sessionId": own, "artifactId": "a".repeat(32) }),
        json!({ "kind": "artifact", "sessionId": own }),
        json!({ "kind": "view", "at": "one" }),
        json!({ "kind": "view", "at": "", "title": "One" }),
        json!({ "kind": "view", "at": "a".repeat(513), "title": "One" }),
        json!({ "kind": "view", "at": "one", "title": "a".repeat(201) }),
        json!({ "kind": "view", "at": "one", "title": " One" }),
        json!({ "kind": "view", "at": "one", "title": "One\nTwo" }),
        json!({ "kind": "view", "at": "one", "title": "One\u{202e}Two" }),
        json!({ "kind": "view", "at": "one", "title": "One", "sessionId": own }),
        json!({ "kind": "page", "url": "https://example.com/", "title": "One" }),
        json!({ "kind": "artifact", "artifactId": "a".repeat(32) }),
        json!({ "kind": "artifact", "sessionId": own, "artifactId": "plan.md" }),
        json!({ "kind": "page", "url": "https://example.com/", "front": true }),
    ] {
        let answered = tab_asked(&mut peer, params.clone()).await;
        assert_eq!(answered["error"]["code"], "invalid_request", "{params}");
    }
}

#[tokio::test]
async fn spec_apptab_001_a_chat_that_cannot_be_looked_up_is_not_called_another_projects() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let (mut peer, _) = gateway.sign_in_to(gateway.started_unchecked()).await;
    let answered = tab_asked(&mut peer, chat(&uuid::Uuid::new_v4().to_string())).await;
    assert_eq!(answered["error"]["code"], "busy", "{answered}");
    let answered = tab_asked(&mut peer, page()).await;
    assert_eq!(
        answered["payload"],
        json!({ "opens": ["page", "session", "artifact", "view", "browser", "terminal", "artifacts"] }),
        "{answered}"
    );
}

#[tokio::test]
async fn spec_apptab_001_a_persons_session_opens_no_apps_tab() {
    let (state, session, _kept, _folder) = owner(
        &nessa_types::permissions::work_and(&[]),
        MembershipRole::Admin,
    )
    .await;
    let refused = dispatch(&state, &session, with("one", "window.openTab", page())).await;
    assert_eq!(code_of(refused), "not_allowed");
}
