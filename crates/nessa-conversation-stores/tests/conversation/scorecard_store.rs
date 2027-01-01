use crate::infrastructure::{CedarScorecardPolicy, LocalConversationStore};
use nessa_conversation_core::scorecard::{
    MarkSteersSentResult, RuleUseRecordSource, RuleUseState, ScorecardAccessFacts, ScorecardAction,
    ScorecardCallerKind, ScorecardOwnerKind, ScorecardPolicyEvaluator, ScorecardSendPlace,
    ScorecardStore, ScorecardStoreError, SteerAskQuery, SteerKind, SteerKindFilter,
    SteerOriginFilter, SteerPageResult, SteerPlaceFilter, StoredRuleUse, StoredSteer,
};
use tempfile::TempDir;

fn open_store() -> (TempDir, LocalConversationStore) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let store = LocalConversationStore::open(&root.join("metadata.sqlite3")).unwrap();
    (dir, store)
}

#[allow(clippy::too_many_arguments)]
fn make_steer(
    id: &str,
    org_id: &str,
    project_id: &str,
    owner_id: &str,
    conversation_id: &str,
    kind: SteerKind,
    origin_kind: &str,
    at_ms: u64,
) -> StoredSteer {
    StoredSteer {
        steer_id: id.into(),
        org_id: org_id.into(),
        project_id: project_id.into(),
        owner_id: owner_id.into(),
        conversation_id: conversation_id.into(),
        chat_title: format!("Title {conversation_id}"),
        turn_id: format!("turn-{id}"),
        turn_number: 1,
        kind,
        origin_kind: origin_kind.into(),
        origin_detail: Some(format!("detail-{origin_kind}")),
        words: Some(format!("words-{id}")),
        before_text: format!("before-{id}"),
        target_text: Some(format!("target-{id}")),
        after_text: Some(format!("after-{id}")),
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

#[test]
fn spec_atrace_006_origin_distinguished_steers_pagination_moved_and_updates() {
    let (_dir, store) = open_store();

    let all_origins = [
        "person",
        "grant",
        "agent",
        "workflow",
        "event",
        "decision_helper",
        "auto_pick",
        "app",
        "plugin",
        "nudge",
        "internal",
    ];
    for (idx, origin) in all_origins.iter().enumerate() {
        let steer = make_steer(
            &format!("s-{idx:02}"),
            "org-1",
            "proj-alpha",
            "alice",
            "conv-1",
            if idx % 2 == 0 {
                SteerKind::Steered
            } else {
                SteerKind::Refused
            },
            origin,
            1_000 + (idx as u64) * 100,
        );
        store.upsert_steer(&steer).unwrap();
    }

    let mut invalid = make_steer(
        "s-bad",
        "org-1",
        "proj-alpha",
        "alice",
        "conv-1",
        SteerKind::Steered,
        "bogus_origin",
        5_000,
    );
    assert!(matches!(
        store.upsert_steer(&invalid),
        Err(ScorecardStoreError::InvalidInput(_))
    ));
    invalid.origin_kind = "person".into();

    assert_eq!(
        store.count_conversation_steers("org-1", "conv-1").unwrap(),
        11
    );

    let human_page_1 = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Project {
                project_id: "proj-alpha".into(),
            },
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::HumanOnly,
            since_ms: None,
            unsent_only: false,
            after_cursor: None,
            limit: 1,
        })
        .unwrap();
    let SteerPageResult::Page { items, more } = human_page_1 else {
        panic!("expected page");
    };
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].steer_id, "s-01");
    assert_eq!(items[0].origin_kind, "grant");
    assert_eq!(more, Some((1, "s-01".to_owned())));

    store
        .upsert_steer(&make_steer(
            "s-99",
            "org-1",
            "proj-alpha",
            "alice",
            "conv-1",
            SteerKind::Steered,
            "person",
            9_999,
        ))
        .unwrap();

    let human_page_2 = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Project {
                project_id: "proj-alpha".into(),
            },
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::HumanOnly,
            since_ms: None,
            unsent_only: false,
            after_cursor: Some("s-01".into()),
            limit: 5,
        })
        .unwrap();
    let SteerPageResult::Page {
        items: items2,
        more: more2,
    } = human_page_2
    else {
        panic!("expected second page");
    };
    assert_eq!(items2.len(), 1);
    assert_eq!(items2[0].steer_id, "s-00");
    assert_eq!(items2[0].origin_kind, "person");
    assert_eq!(more2, None);

    let workflow_only = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Chat {
                conversation_id: "conv-1".into(),
            },
            kind: SteerKindFilter::Specific(SteerKind::Refused),
            origin: SteerOriginFilter::Specific("workflow".into()),
            since_ms: Some(1_200),
            unsent_only: true,
            after_cursor: None,
            limit: 10,
        })
        .unwrap();
    let SteerPageResult::Page {
        items: wf_items, ..
    } = workflow_only
    else {
        panic!("expected workflow page");
    };
    assert_eq!(wf_items.len(), 1);
    assert_eq!(wf_items[0].steer_id, "s-03");

    let moved_missing = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Everywhere,
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::HumanOnly,
            since_ms: None,
            unsent_only: false,
            after_cursor: Some("s-03".into()),
            limit: 5,
        })
        .unwrap();
    assert_eq!(moved_missing, SteerPageResult::Moved);

    let mut stopped = make_steer(
        "s-stop",
        "org-1",
        "default",
        "alice",
        "conv-stop",
        SteerKind::Stopped,
        "person",
        20_000,
    );
    stopped.words = None;
    stopped.after_text = None;
    store.upsert_steer(&stopped).unwrap();

    store
        .upsert_steer(&make_steer(
            "s-bob-default",
            "org-1",
            "default",
            "bob",
            "conv-bob",
            SteerKind::Steered,
            "person",
            21_000,
        ))
        .unwrap();

    let alice_default = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Project {
                project_id: "default".into(),
            },
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::Any,
            since_ms: None,
            unsent_only: false,
            after_cursor: None,
            limit: 10,
        })
        .unwrap();
    let SteerPageResult::Page {
        items: default_items,
        ..
    } = alice_default
    else {
        panic!("expected default project page");
    };
    assert_eq!(default_items.len(), 1);
    assert_eq!(default_items[0].steer_id, "s-stop");

    assert!(store
        .update_latest_unanswered_stop_steer(
            "conv-stop",
            Some("Use SQLite instead"),
            "Switched to SQLite adapter",
        )
        .unwrap());
    assert_eq!(
        store
            .update_steers_chat_title("conv-stop", "Renamed Chat")
            .unwrap(),
        1
    );

    store.upsert_steer(&stopped).unwrap();
    let loaded = store
        .get_steers_by_ids("org-1", &["s-stop".to_owned()])
        .unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].words.as_deref(), Some("Use SQLite instead"));
    assert_eq!(
        loaded[0].after_text.as_deref(),
        Some("Switched to SQLite adapter")
    );
    assert_eq!(loaded[0].chat_title, "Renamed Chat");
}

#[test]
fn spec_atrace_007_idempotent_steer_send_requests_and_evaluated_marks() {
    let (_dir, store) = open_store();
    store
        .upsert_steer(&make_steer(
            "s-1",
            "org-1",
            "proj-1",
            "alice",
            "conv-1",
            SteerKind::Steered,
            "person",
            1_000,
        ))
        .unwrap();
    store
        .upsert_steer(&make_steer(
            "s-2",
            "org-1",
            "proj-1",
            "alice",
            "conv-1",
            SteerKind::ChangedPlan,
            "person",
            2_000,
        ))
        .unwrap();

    assert_eq!(
        store
            .find_steer_send_request("org-1", "alice", "req-send-1")
            .unwrap(),
        None
    );

    let first = store
        .mark_steers_sent(
            "org-1",
            "alice",
            "req-send-1",
            "started-conv-1",
            &["s-1".into(), "s-2".into()],
            5_000,
        )
        .unwrap();
    assert_eq!(
        first,
        MarkSteersSentResult::Recorded {
            started_conversation_id: "started-conv-1".into(),
            updated_count: 2,
        }
    );

    let retry = store
        .mark_steers_sent(
            "org-1",
            "alice",
            "req-send-1",
            "different-conv-on-retry",
            &["s-1".into()],
            9_000,
        )
        .unwrap();
    assert_eq!(
        retry,
        MarkSteersSentResult::Existing {
            started_conversation_id: "started-conv-1".into(),
            created_at_ms: 5_000,
        }
    );

    let unsent = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Chat {
                conversation_id: "conv-1".into(),
            },
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::Any,
            since_ms: None,
            unsent_only: true,
            after_cursor: None,
            limit: 10,
        })
        .unwrap();
    assert_eq!(
        unsent,
        SteerPageResult::Page {
            items: Vec::new(),
            more: None,
        }
    );

    let moved_after_send = store
        .query_steers(&SteerAskQuery {
            org_id: "org-1".into(),
            owner_id: "alice".into(),
            place: SteerPlaceFilter::Chat {
                conversation_id: "conv-1".into(),
            },
            kind: SteerKindFilter::Any,
            origin: SteerOriginFilter::Any,
            since_ms: None,
            unsent_only: true,
            after_cursor: Some("s-2".into()),
            limit: 10,
        })
        .unwrap();
    assert_eq!(moved_after_send, SteerPageResult::Moved);

    assert_eq!(
        store
            .mark_steers_evaluated("org-1", &["s-1".into()], 7_500)
            .unwrap(),
        1
    );
    store
        .upsert_steer(&make_steer(
            "s-1",
            "org-1",
            "proj-1",
            "alice",
            "conv-1",
            SteerKind::Steered,
            "person",
            1_000,
        ))
        .unwrap();
    let loaded = store
        .get_steers_by_ids("org-1", &["s-1".into(), "s-2".into()])
        .unwrap();
    assert_eq!(loaded[0].steer_id, "s-2");
    assert_eq!(loaded[0].sent_at_ms, Some(5_000));
    assert_eq!(loaded[0].evaluated_at_ms, None);
    assert_eq!(loaded[1].steer_id, "s-1");
    assert_eq!(loaded[1].sent_at_ms, Some(5_000));
    assert_eq!(loaded[1].evaluated_at_ms, Some(7_500));
}

#[test]
fn spec_atrace_008_project_rule_uses_upsert_and_ordered_reads() {
    let (_dir, store) = open_store();
    let u1 = StoredRuleUse {
        use_id: "use-1".into(),
        org_id: "org-1".into(),
        project_id: "proj-1".into(),
        conversation_id: "conv-1".into(),
        turn_number: 2,
        turn_id: "turn-2".into(),
        tool_call_id: None,
        rule_id: "rule-cedar".into(),
        rule_rev: 3,
        state: RuleUseState::Followed,
        source: RuleUseRecordSource::Turn,
        note: "Cited rule-cedar@3 in reply".into(),
        at_ms: 2_000,
    };
    let u2 = StoredRuleUse {
        use_id: "use-2".into(),
        org_id: "org-1".into(),
        project_id: "proj-1".into(),
        conversation_id: "conv-1".into(),
        turn_number: 1,
        turn_id: "turn-1".into(),
        tool_call_id: Some("call-9".into()),
        rule_id: "rule-cedar".into(),
        rule_rev: 2,
        state: RuleUseState::Corrected,
        source: RuleUseRecordSource::Steer,
        note: "Steered away from hand-written policy check".into(),
        at_ms: 1_000,
    };
    store.upsert_rule_use(&u1).unwrap();
    store.upsert_rule_use(&u2).unwrap();
    store.upsert_rule_use(&u1).unwrap();

    let conv_uses = store
        .list_conversation_rule_uses("org-1", "conv-1")
        .unwrap();
    assert_eq!(conv_uses, vec![u2.clone(), u1.clone()]);

    let proj_uses = store
        .list_project_rule_uses("org-1", "proj-1", Some("rule-cedar"))
        .unwrap();
    assert_eq!(proj_uses, vec![u2, u1]);
    assert!(store
        .list_project_rule_uses("org-1", "proj-1", Some("other-rule"))
        .unwrap()
        .is_empty());
}

#[test]
fn cross_conversation_steer_and_rule_use_id_collisions_are_rejected_without_overwriting() {
    let (_dir, store) = open_store();
    let alice_steer = StoredSteer {
        steer_id: "shared-steer-id".into(),
        org_id: "org-alice".into(),
        project_id: "default".into(),
        owner_id: "alice".into(),
        conversation_id: "conv-alice".into(),
        chat_title: "Alice Private Chat".into(),
        turn_id: "exec-1".into(),
        turn_number: 1,
        kind: SteerKind::Stopped,
        origin_kind: "person".into(),
        origin_detail: None,
        words: Some("Alice confidential words".into()),
        before_text: "Running".into(),
        target_text: None,
        after_text: None,
        at_ms: 1_000,
        sent_at_ms: None,
        evaluated_at_ms: None,
    };
    store.upsert_steer(&alice_steer).unwrap();

    let bob_takeover = StoredSteer {
        org_id: "org-bob".into(),
        owner_id: "bob".into(),
        conversation_id: "conv-bob".into(),
        chat_title: "".into(),
        words: None,
        ..alice_steer.clone()
    };
    assert!(matches!(
        store.upsert_steer(&bob_takeover),
        Err(ScorecardStoreError::InvalidInput(_))
    ));
    assert!(store
        .get_steers_by_ids("org-bob", &["shared-steer-id".into()])
        .unwrap()
        .is_empty());
    let preserved = store
        .get_steers_by_ids("org-alice", &["shared-steer-id".into()])
        .unwrap();
    assert_eq!(preserved, vec![alice_steer]);

    let alice_use = StoredRuleUse {
        use_id: "shared-use-id".into(),
        org_id: "org-alice".into(),
        project_id: "default".into(),
        conversation_id: "conv-alice".into(),
        turn_number: 1,
        turn_id: "exec-1".into(),
        tool_call_id: None,
        rule_id: "r1".into(),
        rule_rev: 1,
        state: RuleUseState::Followed,
        source: RuleUseRecordSource::Turn,
        note: "Alice rule note".into(),
        at_ms: 1_000,
    };
    store.upsert_rule_use(&alice_use).unwrap();
    let bob_use = StoredRuleUse {
        org_id: "org-bob".into(),
        conversation_id: "conv-bob".into(),
        note: "Bob overwrite".into(),
        ..alice_use.clone()
    };
    assert!(matches!(
        store.upsert_rule_use(&bob_use),
        Err(ScorecardStoreError::InvalidInput(_))
    ));
    assert!(store
        .list_conversation_rule_uses("org-bob", "conv-bob")
        .unwrap()
        .is_empty());
    assert_eq!(
        store
            .list_conversation_rule_uses("org-alice", "conv-alice")
            .unwrap(),
        vec![alice_use]
    );
}

fn base_policy_facts() -> ScorecardAccessFacts {
    ScorecardAccessFacts {
        caller_id: "alice".into(),
        caller_organization: "org-1".into(),
        caller_app_namespace: "nessa".into(),
        caller_kind: ScorecardCallerKind::Person,
        member_groups: Vec::new(),
        grant_capabilities: Vec::new(),
        grant_binding_owner: None,
        app_acts_for: None,
        app_rights: Vec::new(),
        target_id: "conv-1".into(),
        target_organization: "org-1".into(),
        target_app_namespace: "nessa".into(),
        target_owner_kind: ScorecardOwnerKind::Person,
        target_owner_id: "alice".into(),
        target_deleted: false,
        target_decision_helper: false,
        target_made_for: None,
        project_owner_kind: Some(ScorecardOwnerKind::Person),
        project_owner_id: Some("alice".into()),
        send_place: Some(ScorecardSendPlace::Chat),
        catalogue_owner_id: Some("alice".into()),
    }
}

#[test]
fn spec_atrace_009_cedar_scorecard_policy_governs_all_reads_and_send_steers() {
    let policy = CedarScorecardPolicy::new().expect("scorecard Cedar policy validates");
    let owner_facts = base_policy_facts();
    for action in ScorecardAction::ALL {
        assert!(
            policy.evaluate(action, &owner_facts).is_allowed(),
            "owner should be allowed for {:?}",
            action
        );
    }

    let mut cross_org = base_policy_facts();
    cross_org.caller_organization = "org-2".into();
    for action in ScorecardAction::ALL {
        assert!(!policy.evaluate(action, &cross_org).is_allowed());
    }

    let mut deleted = base_policy_facts();
    deleted.target_deleted = true;
    for action in ScorecardAction::ALL {
        assert!(!policy.evaluate(action, &deleted).is_allowed());
    }

    let mut grant_reader = base_policy_facts();
    grant_reader.caller_id = "viewer".into();
    grant_reader.caller_kind = ScorecardCallerKind::GrantReader;
    grant_reader.grant_capabilities = vec!["read".into()];
    grant_reader.grant_binding_owner = Some("alice".into());
    for allowed in [
        ScorecardAction::Overview,
        ScorecardAction::Tools,
        ScorecardAction::Runs,
        ScorecardAction::Rules,
        ScorecardAction::SteersChat,
    ] {
        assert!(policy.evaluate(allowed, &grant_reader).is_allowed());
    }
    for denied in [
        ScorecardAction::SteersProject,
        ScorecardAction::SteersEverywhere,
        ScorecardAction::SendSteers,
    ] {
        assert!(!policy.evaluate(denied, &grant_reader).is_allowed());
    }

    let mut group_member = base_policy_facts();
    group_member.caller_id = "bob".into();
    group_member.member_groups = vec!["team-eng".into()];
    group_member.target_owner_kind = ScorecardOwnerKind::Group;
    group_member.target_owner_id = "team-eng".into();
    group_member.project_owner_kind = Some(ScorecardOwnerKind::Group);
    group_member.project_owner_id = Some("team-eng".into());
    group_member.send_place = Some(ScorecardSendPlace::Project);
    assert!(policy
        .evaluate(ScorecardAction::SteersProject, &group_member)
        .is_allowed());
    assert!(policy
        .evaluate(ScorecardAction::SendSteers, &group_member)
        .is_allowed());
    assert!(!policy
        .evaluate(ScorecardAction::SteersEverywhere, &group_member)
        .is_allowed());

    let mut read_only_app = base_policy_facts();
    read_only_app.caller_id = "app:nessa.observer".into();
    read_only_app.caller_kind = ScorecardCallerKind::App;
    read_only_app.app_acts_for = Some("alice".into());
    read_only_app.app_rights = vec!["sessions.read.everywhere".into()];
    assert!(policy
        .evaluate(ScorecardAction::Overview, &read_only_app)
        .is_allowed());
    assert!(policy
        .evaluate(ScorecardAction::SteersEverywhere, &read_only_app)
        .is_allowed());
    assert!(!policy
        .evaluate(ScorecardAction::SendSteers, &read_only_app)
        .is_allowed());

    let mut helper_chat_app = read_only_app.clone();
    helper_chat_app.target_decision_helper = true;
    assert!(!policy
        .evaluate(ScorecardAction::Overview, &helper_chat_app)
        .is_allowed());

    let mut helper_turn = base_policy_facts();
    helper_turn.caller_kind = ScorecardCallerKind::Helper;
    assert!(!policy
        .evaluate(ScorecardAction::Overview, &helper_turn)
        .is_allowed());
}
