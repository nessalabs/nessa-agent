use super::*;
use crate::conversation::application::stand_ins::StandInPermissionRules;
use crate::conversation::application::RuleCatalogError;

async fn listed(state: &ProductRouteState, session: &AuthenticatedSession) -> OutgoingMessage {
    let mut list = request("list", "conversation.permissionRules");
    list.params = json!({ "requestId": "list" });
    dispatch(state, session, list).await
}

async fn revoked(state: &ProductRouteState, session: &AuthenticatedSession) -> OutgoingMessage {
    let mut revoke = request("revoke", "conversation.revokePermissionRule");
    revoke.params = json!({ "requestId": "revoke", "ruleId": "kept" });
    dispatch(state, session, revoke).await
}

fn payload(message: OutgoingMessage) -> Value {
    let OutgoingMessage::Response(response) = message else {
        panic!("response expected");
    };
    assert!(response.ok, "{:?}", response.error);
    response.payload.expect("a payload")
}

#[tokio::test]
async fn a_rule_store_that_breaks_answers_try_again_and_keeps_the_rule() {
    let rules = Arc::new(StandInPermissionRules::holding(vec![
        StandInPermissionRules::rule("kept"),
    ]));
    let (state, _authority) = fixture(MembershipRole::Admin);
    let state = state.with_permission_rules(rules.clone());
    let session = authenticate(&state).await;

    for (fault, code) in [
        (RuleCatalogError::Unavailable, "temporarily_unavailable"),
        (RuleCatalogError::Refused, "forbidden"),
    ] {
        rules.break_catalog(fault);
        assert_eq!(code_of(listed(&state, &session).await), code);
        assert_eq!(code_of(revoked(&state, &session).await), code);
    }

    rules.mend_catalog();
    let kept = payload(listed(&state, &session).await);
    assert_eq!(kept["rules"][0]["id"], "kept");
    assert_eq!(payload(revoked(&state, &session).await)["applied"], true);
    assert_eq!(payload(revoked(&state, &session).await)["applied"], false);
}

#[tokio::test]
async fn the_state_hands_out_one_board_for_rules_and_reviews() {
    let rules = Arc::new(StandInPermissionRules::default());
    let (state, _authority) = fixture(MembershipRole::Admin);
    let state = state.with_permission_rules(rules.clone());
    let board = state.conversation.review_board.clone().expect("a board");
    let (generation, _) = board.current();
    rules.waiting(&ReviewNotice {
        conversation_id: "conversation".into(),
        execution_id: ExecutionId::new("turn").unwrap(),
        permission_id: PermissionId::new("review").unwrap(),
        tool: "Bash".into(),
    });
    assert!(!board.is_current(generation, board.visibility()));
    assert_eq!(board.current().1[0].tool, "Bash");
}
