use super::{new_id, opened, owned, raw, LocalConversationStore};
use crate::application::{
    ConversationAgentSwitch, ConversationAgentSwitchState, ConversationError,
    ConversationModeRequest, ConversationModeRequestState, ConversationModelApplication,
    ConversationModelRequest, ConversationModelRequestState, ConversationModelSelection,
    ConversationRepository, SelectionRecord, SettledChoice, SwitchOrigin,
};
use crate::infrastructure::ConversationStoreOpenError;
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::selection::Cause;
use nessa_conversation_core::ConversationId;
use nessa_data::local::OpenError;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::ConversationModelChangeEffect;
use nessa_types::agents::AgentId;

fn intent(id: ConversationId) -> ConversationModelRequest {
    ConversationModelRequest {
        recovery: None,
        terminal_failure_code: None,
        agent: AgentId::CLAUDE,
        conversation_id: id,
        organization_id: OrganizationId::new("org").unwrap(),
        request_id: "model-choice".into(),
        initiator_principal_id: PrincipalId::new("alice").unwrap(),
        initiator_surface_id: "desktop".into(),
        prior_identity: ProviderIdentity::new("provider", "test-model", "same-context").unwrap(),
        requested_identity: ProviderIdentity::new("provider", "second-model", "same-context")
            .unwrap(),
        prior_model: ConversationModelId::new("test-model").unwrap(),
        prior_approval_mode: ConversationApprovalMode::Ask,
        requested_model: ConversationModelId::new("second-model").unwrap(),
        state: ConversationModelRequestState::Pending,
        application: None,
        requested_at_ms: 20,
    }
}
fn applied(request: &ConversationModelRequest) -> ConversationModelApplication {
    ConversationModelApplication::Applied(ConversationModelSelection {
        model: request.requested_model.clone(),
        approval_mode: ConversationApprovalMode::Auto,
        effect: ConversationModelChangeEffect::NextTurn,
    })
}

#[tokio::test]
async fn acknowledged_model_and_native_mode_commit_together_and_survive_reopen() {
    let opened = opened();
    let id = new_id();
    opened.store.create(owned(&id)).await.unwrap();
    let request = intent(id.clone());
    assert_eq!(
        opened
            .store
            .begin_model_change(request.clone())
            .await
            .unwrap(),
        request
    );
    assert_eq!(
        opened.store.load(&id).await.unwrap().unwrap().model(),
        &request.prior_model
    );
    assert!(matches!(
        opened
            .store
            .finish_model_change(
                &id,
                &request.request_id,
                ConversationModelRequestState::Applied,
                None
            )
            .await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    let observed = opened
        .store
        .observe_model_application(&id, &request.request_id, applied(&request))
        .await
        .unwrap();
    assert_eq!(
        opened
            .store
            .load(&id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Ask
    );
    let expected = ConversationModelRequest {
        state: ConversationModelRequestState::Applied,
        ..observed
    };
    assert_eq!(
        opened
            .store
            .finish_model_change(
                &id,
                &request.request_id,
                ConversationModelRequestState::Applied,
                None
            )
            .await
            .unwrap(),
        expected
    );
    let row = opened.store.load(&id).await.unwrap().unwrap();
    assert_eq!(row.model(), &request.requested_model);
    assert_eq!(row.approval_mode(), ConversationApprovalMode::Auto);
    assert!(opened
        .store
        .pending_model_change(&id)
        .await
        .unwrap()
        .is_none());
    let reopened = LocalConversationStore::open(&opened.path).unwrap();
    assert_eq!(
        reopened
            .selection(&id, &request.request_id)
            .await
            .unwrap()
            .and_then(SelectionRecord::native),
        Some(expected.clone())
    );
    assert_eq!(
        reopened
            .finish_model_change(
                &id,
                &request.request_id,
                ConversationModelRequestState::Applied,
                None
            )
            .await
            .unwrap(),
        expected
    );
}

#[tokio::test]
async fn retries_cannot_change_actor_surface_target_or_native_observation() {
    let opened = opened();
    let id = new_id();
    opened.store.create(owned(&id)).await.unwrap();
    let request = intent(id.clone());
    opened
        .store
        .begin_model_change(request.clone())
        .await
        .unwrap();
    for altered in [
        ConversationModelRequest {
            initiator_principal_id: PrincipalId::new("mallory").unwrap(),
            ..request.clone()
        },
        ConversationModelRequest {
            initiator_surface_id: "other".into(),
            ..request.clone()
        },
        ConversationModelRequest {
            requested_model: ConversationModelId::new("third-model").unwrap(),
            ..request.clone()
        },
        ConversationModelRequest {
            requested_identity: ProviderIdentity::new("provider", "second-model", "other-context")
                .unwrap(),
            ..request.clone()
        },
    ] {
        assert!(matches!(
            opened.store.begin_model_change(altered).await,
            Err(ConversationError::RequestConflict)
        ));
    }
    let wrong = ConversationModelApplication::Applied(ConversationModelSelection {
        model: ConversationModelId::new("third-model").unwrap(),
        approval_mode: ConversationApprovalMode::Auto,
        effect: ConversationModelChangeEffect::NextTurn,
    });
    assert!(matches!(
        opened
            .store
            .observe_model_application(&id, &request.request_id, wrong)
            .await,
        Err(ConversationError::RequestConflict)
    ));
    opened
        .store
        .observe_model_application(&id, &request.request_id, applied(&request))
        .await
        .unwrap();
    assert!(matches!(
        opened
            .store
            .observe_model_application(
                &id,
                &request.request_id,
                ConversationModelApplication::Uncertain(Cause::Interrupted)
            )
            .await,
        Err(ConversationError::RequestConflict)
    ));
    assert!(matches!(
        opened
            .store
            .finish_model_change(
                &new_id(),
                &request.request_id,
                ConversationModelRequestState::Applied,
                None
            )
            .await,
        Err(ConversationError::NotFound)
    ));
    assert_eq!(
        opened.store.load(&id).await.unwrap().unwrap().model(),
        &request.prior_model
    );
}

#[tokio::test]
async fn model_and_permission_intents_exclude_each_other_before_effects() {
    let opened = opened();
    let id = new_id();
    opened.store.create(owned(&id)).await.unwrap();
    let request = intent(id.clone());
    opened
        .store
        .begin_model_change(request.clone())
        .await
        .unwrap();
    let mode = ConversationModeRequest {
        conversation_id: id.clone(),
        organization_id: request.organization_id.clone(),
        request_id: "permission-choice".into(),
        initiator_principal_id: request.initiator_principal_id.clone(),
        initiator_surface_id: request.initiator_surface_id.clone(),
        prior: request.prior_approval_mode,
        requested: ConversationApprovalMode::Full,
        state: ConversationModeRequestState::Pending,
        application: None,
        requested_at_ms: 21,
    };
    assert!(matches!(
        opened.store.begin_mode_change(mode.clone()).await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    opened
        .store
        .observe_model_application(
            &id,
            &request.request_id,
            ConversationModelApplication::Refused(Cause::Audit),
        )
        .await
        .unwrap();
    opened
        .store
        .finish_model_change(
            &id,
            &request.request_id,
            ConversationModelRequestState::NotApplied,
            None,
        )
        .await
        .unwrap();
    opened.store.begin_mode_change(mode).await.unwrap();
    let second = ConversationModelRequest {
        request_id: "next-model".into(),
        ..request
    };
    assert!(matches!(
        opened.store.begin_model_change(second).await,
        Err(ConversationError::ModelChangeUncertain)
    ));
}

#[test]
fn earlier_current_version_shape_is_refused_without_creating_a_model_journal() {
    let opened = opened();
    drop(opened.store);
    let version_before: i64 = raw(&opened.path)
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    raw(&opened.path)
        .execute_batch("DROP TABLE model_requests;")
        .unwrap();
    assert!(matches!(
        LocalConversationStore::open(&opened.path),
        Err(crate::infrastructure::ConversationStoreOpenError::Metadata(
            nessa_data::local::OpenError::Damaged(_)
        ))
    ));
    let tables: i64 = raw(&opened.path)
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='model_requests'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    let version_after: i64 = raw(&opened.path)
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version_after, version_before);
}

#[test]
fn a_partial_current_shape_or_missing_pending_constraint_is_refused_at_open() {
    for mutation in [
        "DROP TABLE model_requests; CREATE TABLE model_requests(conversation_id TEXT,request_id TEXT) STRICT;",
        "DROP INDEX one_pending_model_request;",
    ] {
        let opened=opened();
        drop(opened.store);
        let version_before: i64 = raw(&opened.path)
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        raw(&opened.path).execute_batch(mutation).unwrap();
        assert!(matches!(LocalConversationStore::open(&opened.path),Err(crate::infrastructure::ConversationStoreOpenError::Metadata(nessa_data::local::OpenError::Damaged(_)))));
        let version:i64=raw(&opened.path).query_row("PRAGMA user_version",[],|row|row.get(0)).unwrap();
        assert_eq!(version,version_before);
    }
}

fn switch(m: &ConversationModelRequest, origin: SwitchOrigin) -> ConversationAgentSwitch {
    ConversationAgentSwitch {
        conversation_id: m.conversation_id.clone(),
        organization_id: m.organization_id.clone(),
        request_id: m.request_id.clone(),
        initiator_principal_id: m.initiator_principal_id.clone(),
        initiator_surface_id: m.initiator_surface_id.clone(),
        origin,
        prior_identity: m.prior_identity.clone(),
        catalog_identity: m.requested_identity.clone(),
        requested_identity: (origin == SwitchOrigin::SetModelFallback)
            .then(|| m.requested_identity.clone()),
        prior_agent: m.agent,
        prior_model: m.prior_model.clone(),
        prior_mode: m.prior_approval_mode,
        requested_agent: if origin == SwitchOrigin::SwitchAgent {
            AgentId::CODEX
        } else {
            m.agent
        },
        requested_model: m.requested_model.clone(),
        target_mode: ConversationApprovalMode::Ask,
        requested_at_ms: m.requested_at_ms,
        state: ConversationAgentSwitchState::Pending,
        failure_code: None,
    }
}

async fn refused(store: &LocalConversationStore, id: &ConversationId) -> ConversationModelRequest {
    let m = intent(id.clone());
    store.create(owned(id)).await.unwrap();
    store.begin_model_change(m.clone()).await.unwrap();
    store
        .observe_model_application(
            id,
            &m.request_id,
            ConversationModelApplication::Refused(Cause::ProviderDeclined),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn spec_model_040_resolver_four_shapes() {
    let db = opened();
    let id = new_id();
    let m = refused(&db.store, &id).await;
    assert_eq!(
        db.store.selection(&id, &m.request_id).await.unwrap(),
        Some(SelectionRecord::Native(m.clone()))
    );
    let s = switch(&m, SwitchOrigin::SetModelFallback);
    for _ in 0..2 {
        assert_eq!(db.store.hand_off_model_request(s.clone()).await.unwrap(), s);
    }
    let mut cases = vec![(id, s)];
    for origin in [SwitchOrigin::SetModelDirect, SwitchOrigin::SwitchAgent] {
        let id = new_id();
        db.store.create(owned(&id)).await.unwrap();
        let m = intent(id.clone());
        let s = switch(&m, origin);
        let invalid = ConversationAgentSwitch {
            requested_agent: if origin == SwitchOrigin::SwitchAgent {
                AgentId::CLAUDE
            } else {
                AgentId::CODEX
            },
            ..s.clone()
        };
        assert!(matches!(
            db.store.begin_agent_switch(invalid).await,
            Err(ConversationError::RequestConflict)
        ));
        db.store.begin_agent_switch(s.clone()).await.unwrap();
        assert!(matches!(
            db.store.begin_model_change(m).await,
            Err(ConversationError::RequestConflict)
        ));
        cases.push((id, s));
    }
    drop(db.store);
    let reopened = LocalConversationStore::open(&db.path).unwrap();
    for (id, s) in cases {
        let Some(SelectionRecord::Switch(saved, prior)) =
            reopened.selection(&id, &s.request_id).await.unwrap()
        else {
            panic!("missing switch")
        };
        assert_eq!(saved, s);
        assert_eq!(
            prior.map(|m| m.state),
            (s.origin == SwitchOrigin::SetModelFallback)
                .then_some(ConversationModelRequestState::HandedOff)
        );
    }
}

#[tokio::test]
async fn spec_model_040_resolver_damaged_metadata() {
    for damage in [
        "DELETE FROM model_requests",
        "DELETE FROM agent_switches",
        "UPDATE agent_switches SET origin='set_model_direct'",
        "UPDATE model_requests SET state='pending'",
        "UPDATE agent_switches SET surface='elsewhere'",
        "UPDATE agent_switches SET initiator='someone'",
        "UPDATE model_requests SET agent='codex'",
        "UPDATE agent_switches SET prior_mode='auto'",
        "UPDATE agent_switches SET requested_at_ms=999",
        "UPDATE agent_switches SET prior_provider='other'",
        "UPDATE agent_switches SET requested_provider='other'",
        "UPDATE agent_switches SET prior_context='other'",
        "UPDATE agent_switches SET requested_context='other'",
        "UPDATE agent_switches SET prior_model='other'",
        "UPDATE agent_switches SET requested_model='other'",
        "UPDATE agent_switches SET failure_code='unrecognized'",
    ] {
        let db = opened();
        let id = new_id();
        let m = refused(&db.store, &id).await;
        db.store
            .hand_off_model_request(switch(&m, SwitchOrigin::SetModelFallback))
            .await
            .unwrap();
        raw(&db.path).execute_batch(damage).unwrap();
        assert!(
            matches!(
                db.store.selection(&id, &m.request_id).await,
                Err(ConversationError::Metadata)
            ),
            "{damage}"
        );
    }
}

#[tokio::test]
async fn spec_model_040_fallback_atomic_fault_injection() {
    let db = opened();
    let id = new_id();
    let m = refused(&db.store, &id).await;
    let s = switch(&m, SwitchOrigin::SetModelFallback);
    raw(&db.path).execute_batch("CREATE TRIGGER block_transfer BEFORE INSERT ON agent_switches BEGIN SELECT RAISE(ABORT,'fault'); END;").unwrap();
    assert!(db.store.hand_off_model_request(s.clone()).await.is_err());
    assert_eq!(
        db.store.selection(&id, &m.request_id).await.unwrap(),
        Some(SelectionRecord::Native(m))
    );
    raw(&db.path)
        .execute_batch("DROP TRIGGER block_transfer")
        .unwrap();
    db.store.hand_off_model_request(s).await.unwrap();
}

#[tokio::test]
async fn spec_model_040_s5a_replays_terminal_code_after_reopen() {
    for code in [
        SessionErrorCode::ModelUnavailable,
        SessionErrorCode::ApprovalModeUnavailable,
        SessionErrorCode::AgentUnsupported,
    ] {
        let db = opened();
        let id = new_id();
        let m = refused(&db.store, &id).await;
        let saved = db
            .store
            .finish_model_change(
                &id,
                &m.request_id,
                ConversationModelRequestState::NotApplied,
                Some(code),
            )
            .await
            .unwrap();
        assert_eq!(saved.application, m.application);
        assert_eq!(saved.terminal_failure_code, Some(code));
        drop(db.store);
        let reopened = LocalConversationStore::open(&db.path).unwrap();
        assert_eq!(
            reopened.selection(&id, &m.request_id).await.unwrap(),
            Some(SelectionRecord::Native(saved))
        );
    }
}

#[tokio::test]
async fn switch_failure_survives_reopen_and_applied_clears_it() {
    for state in [
        ConversationAgentSwitchState::NotApplied,
        ConversationAgentSwitchState::Applied,
    ] {
        let db = opened();
        let id = new_id();
        let m = refused(&db.store, &id).await;
        db.store
            .hand_off_model_request(switch(&m, SwitchOrigin::SetModelFallback))
            .await
            .unwrap();
        db.store
            .note_switch_failure(&id, &m.request_id, SessionErrorCode::AgentSignInRequired)
            .await
            .unwrap();
        drop(db.store);
        let reopened = LocalConversationStore::open(&db.path).unwrap();
        let s = reopened
            .finish_agent_switch(&id, &m.request_id, state)
            .await
            .unwrap();
        assert_eq!(
            s.failure_code,
            (state == ConversationAgentSwitchState::NotApplied)
                .then_some(SessionErrorCode::AgentSignInRequired)
        );
        assert_eq!(
            reopened
                .selection(&id, &m.request_id)
                .await
                .unwrap()
                .and_then(SelectionRecord::switch),
            Some(s)
        );
    }
}

#[tokio::test]
async fn spec_model_033_s20_mode_change_conflict() {
    let opened = opened();
    let id = new_id();
    opened.store.create(owned(&id)).await.unwrap();
    let request = intent(id.clone());
    let pending = switch(&request, SwitchOrigin::SetModelDirect);
    opened
        .store
        .begin_agent_switch(pending.clone())
        .await
        .unwrap();
    let mode = ConversationModeRequest {
        conversation_id: id.clone(),
        organization_id: request.organization_id,
        request_id: "permission-choice".into(),
        initiator_principal_id: request.initiator_principal_id,
        initiator_surface_id: request.initiator_surface_id,
        prior: request.prior_approval_mode,
        requested: ConversationApprovalMode::Full,
        state: ConversationModeRequestState::Pending,
        application: None,
        requested_at_ms: 21,
    };
    assert!(matches!(
        opened.store.begin_mode_change(mode).await,
        Err(ConversationError::RequestConflict)
    ));
    assert_eq!(
        opened.store.pending_agent_switch(&id).await.unwrap(),
        Some(pending)
    );
    assert!(opened
        .store
        .pending_mode_change(&id)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn a_settled_choice_moves_the_catalogue_once_and_waits_for_no_pending_choice() {
    let opened = opened();
    let id = new_id();
    let made = owned(&id);
    opened.store.create(made).await.unwrap();
    let choice = SettledChoice {
        agent: AgentId::CODEX,
        model: ConversationModelId::new("chosen-there").unwrap(),
        approval_mode: ConversationApprovalMode::Auto,
    };
    let revision = |id: &ConversationId| {
        raw(&opened.path)
            .query_row(
                "SELECT change_revision FROM conversations WHERE id=?1",
                [id.to_string()],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };
    let before = revision(&id);
    let settled = opened
        .store
        .settle_choice(&id, choice.clone())
        .await
        .unwrap();
    assert_eq!(settled.agent(), Some(AgentId::CODEX));
    assert_eq!(opened.store.load(&id).await.unwrap(), Some(settled.clone()));
    let after = revision(&id);
    assert!(after > before);
    assert_eq!(
        opened.store.settle_choice(&id, choice).await.unwrap(),
        settled
    );
    assert_eq!(revision(&id), after);
}

#[test]
fn a_switch_without_identity_evidence_is_refused_in_place() {
    let opened = opened();
    drop(opened.store);
    let db = raw(&opened.path);
    let version = || {
        db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(), 29);
    for column in [
        "prior_provider",
        "prior_context",
        "catalog_provider",
        "catalog_context",
        "requested_provider",
        "requested_context",
    ] {
        db.execute_batch(&format!("ALTER TABLE agent_switches DROP COLUMN {column};"))
            .unwrap();
    }
    let shape = || {
        db.query_row(
            "SELECT sql FROM sqlite_master WHERE name='agent_switches'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap()
    };
    let before = shape();
    assert!(matches!(
        LocalConversationStore::open(&opened.path),
        Err(ConversationStoreOpenError::Metadata(OpenError::Damaged(_)))
    ));
    assert_eq!(shape(), before);
    assert_eq!(version(), 29);
}

#[tokio::test]
async fn project_rule_uses_migrates_from_28_guards_cross_chat_conflict_and_deletes_with_project() {
    use crate::application::{
        ConversationError, ConversationSummaries, RuleUseRecordSource, RuleUseState, StoredRuleUse,
    };

    let opened_store = opened();
    drop(opened_store.store);
    raw(&opened_store.path)
        .execute_batch("DROP TABLE project_rule_uses; PRAGMA user_version = 28;")
        .unwrap();

    let store = LocalConversationStore::open(&opened_store.path).unwrap();
    let v: i64 = raw(&opened_store.path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 29);

    let org = OrganizationId::new("org").unwrap();
    let chat_a = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let chat_b = ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap();
    let use_a = StoredRuleUse {
        use_id: StoredRuleUse::namespaced_id(&chat_a, "turn", "exec-1:no-unwrap:2"),
        org_id: "org".into(),
        project_id: "proj-1".into(),
        conversation_id: chat_a.to_string(),
        turn_number: 1,
        turn_id: "exec-1".into(),
        tool_call_id: None,
        rule_id: "no-unwrap".into(),
        rule_rev: 2,
        state: RuleUseState::Followed,
        source: RuleUseRecordSource::Turn,
        note: "Used checked result.".into(),
        at_ms: 1_000,
    };
    store.upsert_rule_use(use_a.clone()).await.unwrap();

    let mut forged = use_a;
    forged.conversation_id = chat_b.to_string();
    forged.note = "forged".into();
    assert!(matches!(
        store.upsert_rule_use(forged).await,
        Err(ConversationError::InvalidInput)
    ));

    let rows_a = store
        .list_conversation_rule_uses(&org, &chat_a)
        .await
        .unwrap();
    assert_eq!(rows_a.len(), 1);
    assert_eq!(rows_a[0].note, "Used checked result.");
    assert!(store
        .list_conversation_rule_uses(&org, &chat_b)
        .await
        .unwrap()
        .is_empty());

    store
        .delete_project_decisions(&org, "proj-1")
        .await
        .unwrap();
    assert!(store
        .list_conversation_rule_uses(&org, &chat_a)
        .await
        .unwrap()
        .is_empty());
}
