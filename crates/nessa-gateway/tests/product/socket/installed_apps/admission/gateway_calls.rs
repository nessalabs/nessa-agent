use super::*;

use super::super::super::sessions_area::{stop, Handler, SessionsArea, STOP};

async fn app_on_an_area(
    may: PluginRight,
    does: Handler,
) -> (Gateway, Board, Arc<SessionsArea>, TestPeer) {
    let gateway = with_an_app_that(may).await;
    let mut board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (area, routes) = SessionsArea::routes(does);
    board.state = board.state.with_only_area(routes);
    let (peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    (gateway, board, area, peer)
}

#[tokio::test]
async fn spec_gwcall_014_an_app_comes_in_with_its_right() {
    let (gateway, board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
    let done = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
    assert_eq!(done["payload"]["stage"], "accepted", "{done}");
    assert_eq!(
        area.reached_by(),
        [nessa_gateway_frame::AdmittedAs::App {
            app: ExtensionAppId::new("notes").unwrap(),
            person: PrincipalId::new("owner").unwrap(),
            project: Some(board.own.clone()),
        }]
    );
    assert!(denials(&gateway.journal.settled(1).await).is_empty());
}

#[tokio::test]
async fn spec_gwcall_014_an_app_without_the_right() {
    let (gateway, _board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsRead, Handler::Answers).await;
    let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    assert_eq!(refused["error"]["applied"], "no", "{refused}");
    assert!(area.reached_by().is_empty());
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), [STOP]);
    let denied = records.last().unwrap();
    let target = denied.target.as_deref();
    assert_eq!(target, Some(OWN_CHAT));
}

#[tokio::test]
async fn spec_gwcall_014_what_a_handler_refuses_an_app_is_journaled_once() {
    let (gateway, _board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Forbids).await;
    let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    assert_eq!(area.reached_by().len(), 1);
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), [STOP]);
    let denied = records.last().unwrap();
    assert_eq!(
        denied.target.as_deref(),
        Some(OWN_CHAT)
    );
}

#[tokio::test]
async fn spec_gwcall_014_a_blocked_app_ends_before_the_handler() {
    let (gateway, _board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
    gateway.rule("b1", true);
    peer.input
        .send(Ok(Message::Text(
            json!({
                "type": "req", "id": "one", "method": STOP, "params": stop(OWN_CHAT)
            })
            .to_string()
            .into(),
        )))
        .unwrap();
    assert_eq!(closed_for(peer.message().await), "authorization_lost");
    assert!(area.reached_by().is_empty());
    let records = gateway.journal.settled(3).await;
    assert_eq!(denials(&records), [STOP]);
}

#[tokio::test]
async fn spec_gwcall_014_a_handler_that_breaks_leaves_the_app_connected() {
    let (_gateway, _board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Breaks).await;
    for id in ["one", "two"] {
        let broke = asked_of(&mut peer, id, STOP, stop(OWN_CHAT)).await;
        assert_eq!(broke["error"]["code"], "internal_error", "{broke}");
        assert_eq!(broke["error"]["applied"], "unknown", "{broke}");
    }
    assert_eq!(area.reached_by().len(), 2);
}

#[tokio::test]
async fn spec_gwcall_014_a_full_lane_refuses_an_app() {
    let (gateway, board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
    let controls = board.state.admission.controls().clone();
    let every = u32::try_from(controls.available_permits()).unwrap();
    let _taken = controls.acquire_many_owned(every).await.unwrap();
    let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
    assert_eq!(refused["error"]["code"], "busy", "{refused}");
    assert!(area.reached_by().is_empty());
    assert!(denials(&gateway.journal.settled(1).await).is_empty());
}

#[tokio::test]
async fn spec_gwcall_014_an_app_whose_access_cannot_be_read() {
    let (gateway, _board, area, mut peer) =
        app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
    gateway
        .unreadable
        .store(true, std::sync::atomic::Ordering::SeqCst);
    peer.input
        .send(Ok(Message::Text(
            json!({ "type": "req", "id": "one", "method": STOP, "params": stop(OWN_CHAT) })
                .to_string()
                .into(),
        )))
        .unwrap();
    assert_eq!(closed_for(peer.message().await), "temporary_unavailable");
    assert!(area.reached_by().is_empty());
    assert!(denials(&gateway.journal.settled(2).await).is_empty());
}

#[tokio::test]
async fn spec_appright_001_a_quiet_apps_question_is_answered_and_not_journaled() {
    let gateway = with_an_app_that(PluginRight::IssuesRead).await;
    let (mut peer, ready) = gateway.sign_in().await;
    assert_eq!(ready["ok"], true, "{ready}");
    for id in ["first", "second"] {
        let alive = asked_of(&mut peer, id, "connection.get", json!({})).await;
        assert_eq!(alive["payload"], ready["payload"], "{alive}");
    }
    let more = json!({ "sessionId": OWN_CHAT });
    let refused = asked_of(&mut peer, "more", "connection.get", more).await;
    assert_eq!(refused["error"]["code"], "invalid_request", "{refused}");
    let refused = asked_of(&mut peer, "denied", "connection.refresh", json!({})).await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), ["connection.refresh"]);
}

struct NeverDone(tokio::sync::Notify);

#[async_trait::async_trait]
impl Handle<nessa_contract_desk::methods::WindowShow> for NeverDone {
    async fn handle(
        &self,
        _: &Caller,
        _: WindowShowParams,
    ) -> Result<WindowShowResult, Refused<nessa_contract_desk::methods::WindowShowError>>
    {
        self.0.notify_one();
        std::future::pending().await
    }
}

#[tokio::test]
async fn spec_appright_001_an_apps_question_is_answered_while_a_call_runs() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let slow = Arc::new(NeverDone(tokio::sync::Notify::new()));
    let state = gateway.started_unchecked().with_areas(
        Routes::new().on::<nessa_contract_desk::methods::WindowShow, _>(&slow),
    );
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let params = json!({ "kind": "session", "sessionId": OWN_CHAT });
    peer.input
        .send(Ok(Message::Text(
            json!({ "type": "req", "id": "slow", "method": "window.show", "params": params })
                .to_string()
                .into(),
        )))
        .unwrap();
    slow.0.notified().await;
    let alive = asked_of(&mut peer, "alive", "connection.get", json!({})).await;
    assert_eq!(alive["ok"], true, "{alive}");
}
