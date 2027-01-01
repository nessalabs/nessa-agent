use super::{
    rule_citations::{filter_admitted_into, CitedRule},
    steers::{
        classify_ask_answer, fold_steers, SteerEvent, SteerOriginGroup, SteerOriginKind,
        SteerSignalKind,
    },
    tools::{EditBlobObservation, ToolCallObservation, ToolOutcomeClass, ToolTracker},
};

fn any_origin() -> SteerOriginKind {
    let idx: usize = usize::from(kani::any::<u8>());
    kani::assume(idx < SteerOriginKind::ALL.len());
    SteerOriginKind::ALL[idx]
}

fn any_signal() -> SteerSignalKind {
    let tag: u8 = kani::any();
    kani::assume(tag < 6);
    match tag {
        0 => SteerSignalKind::MidTurnSteer {
            offset: usize::from(kani::any::<u8>()),
        },
        1 => SteerSignalKind::StopReprompt {
            gap_ms: u64::from(kani::any::<u16>()),
        },
        2 => SteerSignalKind::PermissionDeny,
        3 => SteerSignalKind::AskOverride {
            own_words: kani::any(),
        },
        4 => SteerSignalKind::ChangeOfPlan,
        _ => SteerSignalKind::WorkRevert,
    }
}

fn any_steer_event() -> SteerEvent {
    SteerEvent {
        origin: any_origin(),
        signal: any_signal(),
    }
}

fn any_tool_outcome() -> ToolOutcomeClass {
    let tag: u8 = kani::any();
    kani::assume(tag < 8);
    match tag {
        0 => ToolOutcomeClass::Ok,
        1 => ToolOutcomeClass::DeniedByPerson,
        2 => ToolOutcomeClass::DeniedByPolicy,
        3 => ToolOutcomeClass::CancelledByStop,
        4 => ToolOutcomeClass::TimedOut,
        5 => ToolOutcomeClass::NonZeroExit {
            code: i32::from(kani::any::<i8>()),
        },
        6 => ToolOutcomeClass::McpTransportFailure,
        _ => ToolOutcomeClass::ProviderToolError,
    }
}

fn any_tool_call() -> ToolCallObservation {
    let has_window: bool = kani::any();
    let exec_window_ms = if has_window {
        let s: u8 = kani::any();
        let e: u8 = kani::any();
        kani::assume(s <= 8 && e <= 8);
        Some((u64::from(s), u64::from(e)))
    } else {
        None
    };
    let key: u8 = kani::any();
    kani::assume(key < 4);
    let fp: Option<u64> = if kani::any() {
        let f: u8 = kani::any();
        kani::assume(f < 4);
        Some(u64::from(f))
    } else {
        None
    };
    ToolCallObservation {
        tool_key: u64::from(key),
        target_fingerprint: fp,
        exec_window_ms,
        outcome: any_tool_outcome(),
        edit: None,
    }
}

fn any_cited_rule_u8() -> CitedRule<u8> {
    let id: u8 = kani::any();
    let rev: u8 = kani::any();
    kani::assume(id < 6 && rev < 4);
    CitedRule::new(id, u64::from(rev))
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_atrace_002_steer_origin_partition_conserved() {
    let origin = any_origin();
    assert_eq!(origin.is_human(), origin.group() == SteerOriginGroup::Human);

    let events = [
        any_steer_event(),
        any_steer_event(),
        any_steer_event(),
        any_steer_event(),
    ];
    let summary = fold_steers(&events);

    assert!(summary.holds_partition());
    assert_eq!(summary.total_steers, 4);
    assert_eq!(
        summary.total_steers,
        summary.human_steers
            + summary.agent_steers
            + summary.workflow_steers
            + summary.system_steers
    );

    let expected_human = events.iter().filter(|e| e.origin.is_human()).count() as u32;
    assert_eq!(summary.human_steers, expected_human);

    kani::cover!(summary.human_steers > 0 && summary.agent_steers > 0);
    kani::cover!(summary.workflow_steers > 0 && summary.system_steers > 0);
}

#[kani::proof]
#[kani::unwind(3)]
fn proof_atrace_002_ask_override_split_conserved() {
    let own_words: bool = kani::any();
    let had_recommendation: bool = kani::any();
    let matched_recommendation: bool = kani::any();

    let classified = classify_ask_answer(own_words, had_recommendation, matched_recommendation);
    match classified {
        None => {
            assert!(!own_words);
            assert!(!had_recommendation || matched_recommendation);
        }
        Some(SteerSignalKind::AskOverride {
            own_words: tagged_own_words,
        }) => {
            assert_eq!(tagged_own_words, own_words);
            if !tagged_own_words {
                assert!(had_recommendation && !matched_recommendation);
            }
            let summary = fold_steers(&[SteerEvent {
                origin: any_origin(),
                signal: SteerSignalKind::AskOverride {
                    own_words: tagged_own_words,
                },
            }]);
            assert!(summary.holds_partition());
            assert_eq!(summary.signals.ask_overrides, 1);
            assert_eq!(
                summary.signals.own_words_overrides + summary.signals.against_recommended_overrides,
                1
            );
        }
        Some(_) => unreachable!(),
    }

    kani::cover!(classified == Some(SteerSignalKind::AskOverride { own_words: true }));
    kani::cover!(classified == Some(SteerSignalKind::AskOverride { own_words: false }));
    kani::cover!(classified.is_none());
}

#[kani::proof]
#[kani::unwind(7)]
fn proof_atrace_002_tool_outcome_partition_conserved() {
    let calls = [any_tool_call(), any_tool_call(), any_tool_call()];
    let mut tracker = ToolTracker::new();
    tracker.record_turn(&calls);

    let tool_ms_u8: u8 = kani::any();
    let active_ms_u8: u8 = kani::any();
    kani::assume(tool_ms_u8 <= 8 && active_ms_u8 <= 8);
    let summary = tracker.summary(u64::from(tool_ms_u8), u64::from(active_ms_u8));

    assert!(summary.holds_partition());
    assert_eq!(summary.total_calls, 3);
    if summary.executed_faults == 0 {
        assert_eq!(summary.consecutive_fail_streak, 0);
    } else {
        assert!(summary.consecutive_fail_streak >= 1 && summary.consecutive_fail_streak <= 3);
    }

    kani::cover!(summary.governance_blocks > 0 && summary.executed_faults == 0);
    kani::cover!(summary.consecutive_fail_streak == 2);
    kani::cover!(summary.max_concurrent_calls >= 2);
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_atrace_002_edit_oscillation_detects_aba_cycle() {
    let path = u64::from(kani::any::<u8>());
    let blob_a = u64::from(kani::any::<u8>());
    let blob_b = u64::from(kani::any::<u8>());
    let blob_c = u64::from(kani::any::<u8>());

    let edits = [
        ToolCallObservation {
            tool_key: 1,
            target_fingerprint: Some(path),
            exec_window_ms: None,
            outcome: ToolOutcomeClass::Ok,
            edit: Some(EditBlobObservation {
                path_hash: path,
                pre_blob_hash: Some(blob_a),
                post_blob_hash: blob_b,
            }),
        },
        ToolCallObservation {
            tool_key: 1,
            target_fingerprint: Some(path),
            exec_window_ms: None,
            outcome: ToolOutcomeClass::Ok,
            edit: Some(EditBlobObservation {
                path_hash: path,
                pre_blob_hash: Some(blob_b),
                post_blob_hash: blob_c,
            }),
        },
    ];

    let mut tracker = ToolTracker::new();
    tracker.record_turn(&edits);
    let summary = tracker.summary(0, 0);

    if blob_a != blob_b && blob_c == blob_a {
        assert_eq!(summary.edit_oscillation_count, 1);
    } else {
        assert_eq!(summary.edit_oscillation_count, 0);
    }

    kani::cover!(blob_a != blob_b && blob_c == blob_a && summary.edit_oscillation_count == 1);
    kani::cover!(blob_a == blob_b && blob_c == blob_a && summary.edit_oscillation_count == 0);
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_atrace_004_admitted_filter_sound() {
    let admitted = [any_cited_rule_u8(), any_cited_rule_u8()];
    kani::assume(admitted[0].rev >= 1 && admitted[1].rev >= 1);

    let parsed = [
        any_cited_rule_u8(),
        any_cited_rule_u8(),
        any_cited_rule_u8(),
    ];
    let mut out = [CitedRule::new(0u8, 0); 3];
    let (kept, dropped) = filter_admitted_into(&parsed, &admitted, &mut out);

    assert!(kept <= out.len());
    let mut i = 0;
    while i < kept {
        let item = out[i];
        assert!(item.rev >= 1);
        assert!(
            (admitted[0].id == item.id && admitted[0].rev == item.rev)
                || (admitted[1].id == item.id && admitted[1].rev == item.rev)
        );
        let mut j = i + 1;
        while j < kept {
            assert!(!(out[j].id == item.id && out[j].rev == item.rev));
            j += 1;
        }
        i += 1;
    }

    kani::cover!(kept == 2 && dropped == 1);
    kani::cover!(kept == 1 && parsed[0] == parsed[1]);
}
