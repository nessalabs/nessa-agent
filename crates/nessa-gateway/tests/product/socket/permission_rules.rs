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
        StandInPermissionRules::rule("kept", "claude"),
    ]));
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&[]),
    );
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
async fn a_review_waiting_on_the_board_the_state_was_given_reaches_the_owner() {
    let conversation = "00000000-0000-4000-8000-00000000000a";
    let rules = Arc::new(StandInPermissionRules::default());
    let (state, _authority) = fixture(MembershipRole::Admin);
    let state = state
        .with_permission_rules(rules.clone())
        .with_passive_read(
            Arc::new(UnpairedBinding),
            repository_of(vec![owned_conversation(conversation, "owner")]),
            Arc::new(GrantedConversation(conversation.into())),
            crate::conversation_test_support::access_policy(),
        );
    let session = authenticate(&state).await;
    rules.waiting(&ReviewNotice {
        conversation_id: conversation.into(),
        execution_id: ExecutionId::new("turn").unwrap(),
        permission_id: PermissionId::new("review").unwrap(),
        tool: "Bash".into(),
    });
    let board = state.conversation.permission_rules.clone().expect("rules");
    let sent = notice_snapshot(board, state, session).await;
    assert_eq!(sent.reviews.len(), 1);
    assert_eq!(sent.reviews[0].tool, "Bash");
}
