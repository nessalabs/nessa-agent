use nessa_contract_sessions::shapes::{
    DecisionDayBucket, DecisionHelperAnswered, DecisionHelperFlags, DecisionHelperNote,
    DecisionHelperReturn, DecisionHelperSettingsState, DecisionOverviewTotals,
    DecisionProjectSummary, DecisionRecentActor, DecisionRecentRow, DecisionsGetHelperQueueResult,
    DecisionsGetOverviewResult,
};
use nessa_conversation::application::{
    DecisionLogEntry, DecisionLogPageResult, StoredDecisionLogRow,
};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{
    AskUndo, DecisionActor, OwnerAsk as AppOwnerAsk, OwnerAskChoice as AppOwnerAskChoice,
    OwnerDecisionOutcome as AppOwnerDecisionOutcome,
};

use super::{log, overview, queue};

fn success<T: serde::Serialize>(frame: &str, answer: &T) -> OutgoingMessage {
    ResponseFrame::success(frame, answer)
        .map(OutgoingMessage::Response)
        .unwrap()
}

fn wide_log_entry(rowid: i64, background_len: usize) -> DecisionLogEntry {
    let ask_id = format!("{rowid:032x}");
    DecisionLogEntry {
        row: StoredDecisionLogRow {
            rowid,
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            organization_id: "org".into(),
            project_id: "payments".into(),
            asked_of: Some("owner".into()),
            ask: AppOwnerAsk {
                ask_id,
                question: "Which rollout strategy should we use?".into(),
                summary: Some("Rollout summary".into()),
                background: Some("b".repeat(background_len)),
                steps: Vec::new(),
                assumptions: Vec::new(),
                choices: vec![
                    AppOwnerAskChoice {
                        label: "Canary".into(),
                        consequence: "Slower".into(),
                        undo: Some(AskUndo::Easy),
                        effort: None,
                        pros: Vec::new(),
                        cons: Vec::new(),
                        detail: None,
                        picks: None,
                    },
                    AppOwnerAskChoice {
                        label: "Full".into(),
                        consequence: "Faster".into(),
                        undo: Some(AskUndo::Costly),
                        effort: None,
                        pros: Vec::new(),
                        cons: Vec::new(),
                        detail: None,
                        picks: None,
                    },
                ],
                recommended: 0,
                reason: "Safer default".into(),
                auto_pick: None,
                access: None,
                asked_of: Some("owner".into()),
                asked_at_ms: 1_000,
                shown_at_ms: Some(1_000),
                call_pause_ended_at_ms: None,
                kind: nessa_session_view::view::OwnerAskKind::Decision,
                screening_deadline_ms: None,
                stakes: None,
                why_you: None,
            },
            outcome: Some(AppOwnerDecisionOutcome::Decided {
                text: "Canary".into(),
                choice: Some(0),
                at_ms: 2_000,
                settled_by: DecisionActor::Pill,
            }),
            settled_by_principal: Some("owner".into()),
            settled_at_ms: Some(2_000),
            reason: Some("Keep rollout small".into()),
            explained_at_ms: Some(2_500),
            changes: Vec::new(),
            asked_at_ms: 1_000,
            shown_at_ms: Some(1_000),
            prediction_choice: None,
            surface_cause: None,
            reopened_ask_id: None,
        },
        against_recommendation: false,
    }
}

#[test]
fn spec_sessarea_029_decision_log_fits_wide_rows_within_frame_and_emits_last_kept_rowid_cursor() {
    let rows: Vec<DecisionLogEntry> = (0..50_i64)
        .map(|offset| wide_log_entry(1000 - offset, 2_000))
        .collect();
    let page = DecisionLogPageResult {
        rows,
        next_cursor: Some("950".into()),
    };

    let fitted =
        log("req-decision-log", page).expect("decisions.listSettled should fit a non-empty prefix");
    assert!(!fitted.items.is_empty());
    assert!(fitted.items.len() < 50);
    let expected_last_rowid = 1000 - (fitted.items.len() as i64) + 1;
    assert_eq!(
        fitted.next.as_deref(),
        Some(expected_last_rowid.to_string().as_str())
    );
    let wire = success("req-decision-log", &fitted).to_wire_text().unwrap();
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
}

#[test]
fn spec_sessarea_029_decision_log_refuses_indivisible_oversized_single_row() {
    let page = DecisionLogPageResult {
        rows: vec![wide_log_entry(42, MAX_PAYLOAD_BYTES as usize)],
        next_cursor: None,
    };
    assert_eq!(
        log("req-oversized", page).err(),
        Some(SharedRefusal::TooLarge)
    );
}

#[test]
fn spec_sessarea_029_decision_log_exact_max_payload_bytes_and_final_row_without_cursor_boundaries()
{
    let base_single = log(
        "req-exact",
        DecisionLogPageResult {
            rows: vec![wide_log_entry(42, 0)],
            next_cursor: None,
        },
    )
    .expect("empty-background row should fit");
    let base_single_len = success("req-exact", &base_single)
        .to_wire_text()
        .unwrap()
        .len();
    let exact_bg_len = (MAX_PAYLOAD_BYTES as usize) - base_single_len;

    let exact_fit = log(
        "req-exact",
        DecisionLogPageResult {
            rows: vec![wide_log_entry(42, exact_bg_len)],
            next_cursor: None,
        },
    )
    .expect("single row at exact MAX_PAYLOAD_BYTES should fit");
    assert_eq!(exact_fit.items.len(), 1);
    assert_eq!(exact_fit.next, None);
    assert_eq!(
        success("req-exact", &exact_fit)
            .to_wire_text()
            .unwrap()
            .len(),
        MAX_PAYLOAD_BYTES as usize
    );

    assert_eq!(
        log(
            "req-exact",
            DecisionLogPageResult {
                rows: vec![wide_log_entry(42, exact_bg_len + 1)],
                next_cursor: None,
            },
        )
        .err(),
        Some(SharedRefusal::TooLarge)
    );

    let base_pair = log(
        "req-final",
        DecisionLogPageResult {
            rows: vec![wide_log_entry(42, 0), wide_log_entry(41, 0)],
            next_cursor: None,
        },
    )
    .expect("two small rows should fit");
    let base_pair_len = success("req-final", &base_pair)
        .to_wire_text()
        .unwrap()
        .len();
    let final_bg_len = (MAX_PAYLOAD_BYTES as usize) - base_pair_len;

    let fitted_final = log(
        "req-final",
        DecisionLogPageResult {
            rows: vec![wide_log_entry(42, 0), wide_log_entry(41, final_bg_len)],
            next_cursor: None,
        },
    )
    .expect("final row without next_cursor should fit at exact MAX_PAYLOAD_BYTES");
    assert_eq!(fitted_final.items.len(), 2);
    assert_eq!(fitted_final.next, None);
    assert_eq!(
        success("req-final", &fitted_final)
            .to_wire_text()
            .unwrap()
            .len(),
        MAX_PAYLOAD_BYTES as usize
    );

    let fitted_with_cursor = log(
        "req-final",
        DecisionLogPageResult {
            rows: vec![wide_log_entry(42, 0), wide_log_entry(41, final_bg_len)],
            next_cursor: Some("40".into()),
        },
    )
    .expect("first row should fit with cursor when final row plus cursor exceeds limit");
    assert_eq!(fitted_with_cursor.items.len(), 1);
    assert_eq!(fitted_with_cursor.next.as_deref(), Some("42"));
}

fn wide_overview(project_id: Option<&str>) -> DecisionsGetOverviewResult {
    let days: Vec<DecisionDayBucket> = (0..14_u64)
        .map(|index| DecisionDayBucket {
            day_ms: 1_700_000_000_000 + index * 86_400_000,
            by_you: index + 1,
            by_helper: index % 3,
        })
        .collect();
    let totals = DecisionOverviewTotals {
        decided: 140,
        by_you: 120,
        by_helper: 20,
        against: 15,
        sent_back: 7,
        guessed: 0,
        predicted: 0,
        rules: 0,
    };
    let projects: Vec<DecisionProjectSummary> = (0..256_usize)
        .map(|index| DecisionProjectSummary {
            project_id: format!("proj-{index:03}"),
            name: format!("{}-{index:03}", "決".repeat(40)),
            totals: DecisionOverviewTotals {
                decided: (256 - index) as u64,
                by_you: (256 - index) as u64,
                by_helper: 0,
                against: 0,
                sent_back: 0,
                guessed: 0,
                predicted: 0,
                rules: 0,
            },
            vision: false,
        })
        .collect();
    let recent: Vec<DecisionRecentRow> = (0..20_usize)
        .map(|index| DecisionRecentRow {
            ask_id: format!("{index:032x}"),
            session_id: Some("00000000-0000-4000-8000-000000000001".into()),
            can_show_anyway: false,
            question: "q".repeat(500),
            answer: "a".repeat(500),
            by: DecisionRecentActor::You,
            against: false,
            taught: Some("t".repeat(500)),
        })
        .collect();
    DecisionsGetOverviewResult {
        project_id: project_id.map(ToOwned::to_owned),
        days,
        totals,
        projects,
        recent,
        proposals: Vec::new(),
        guesses: Vec::new(),
        next_question: None,
        helper: DecisionHelperSettingsState {
            defaults: DecisionHelperFlags {
                screen: true,
                send_back: false,
                easy_choices: "wait".into(),
                easy_after_seconds: 300,
                ask_why: true,
                rule_questions: true,
                agent: None,
                model: None,
            },
            own: None,
            revision: 1,
        },
        notes: Vec::new(),
        truncated: false,
        notes_truncated: false,
    }
}

#[test]
fn spec_sessarea_029_helper_queue_and_overview_notes_fit_within_max_payload_bytes() {
    let wide_returns: Vec<DecisionHelperReturn> = (0..64_usize)
        .map(|i| DecisionHelperReturn {
            session_id: "00000000-0000-4000-8000-000000000001".into(),
            ask_id: format!("{i:032x}"),
            question: "q".repeat(160),
            why: "w".repeat(1024),
            at_ms: 1_000 + i as u64,
        })
        .collect();
    let fitted = queue(
        "req-queue",
        DecisionsGetHelperQueueResult {
            screening: 3,
            returned: wide_returns,
            answered: Vec::new(),
            truncated: false,
        },
    )
    .expect("helperQueue must fit");
    let wire = success("req-queue", &fitted)
        .to_wire_text()
        .expect("serialize");
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted.truncated);
    assert!(!fitted.returned.is_empty());

    let already_cut = queue(
        "req-queue",
        DecisionsGetHelperQueueResult {
            screening: 0,
            returned: fitted.returned.into_iter().take(1).collect(),
            answered: Vec::new(),
            truncated: true,
        },
    )
    .expect("one row fits");
    assert!(already_cut.truncated);

    let both = queue(
        "req-queue",
        DecisionsGetHelperQueueResult {
            screening: 0,
            returned: (0..64_usize)
                .map(|i| DecisionHelperReturn {
                    session_id: "00000000-0000-4000-8000-000000000001".into(),
                    ask_id: format!("{i:032x}"),
                    question: "q".repeat(160),
                    why: "w".repeat(1024),
                    at_ms: 1_000 - i as u64,
                })
                .collect(),
            answered: (0..64_usize)
                .map(|i| DecisionHelperAnswered {
                    session_id: "00000000-0000-4000-8000-000000000001".into(),
                    ask_id: format!("{:032x}", 100 + i),
                    question: "q".repeat(160),
                    choice: "c".repeat(80),
                    reason: "r".repeat(1024),
                    at_ms: 2_000 - i as u64,
                })
                .collect(),
            truncated: false,
        },
    )
    .expect("both lists must fit");
    let wire = success("req-queue", &both)
        .to_wire_text()
        .expect("serialize");
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(both.truncated);
    assert!(!both.answered.is_empty());
    assert!(both.returned.is_empty(), "the newest rows are kept");
    assert_eq!(both.answered[0].at_ms, 2_000);

    let mut wide = wide_overview(None);
    wide.notes = (0..64_usize)
        .map(|i| DecisionHelperNote {
            note_id: format!("note_{i:02}"),
            text: "n".repeat(240),
            source: "s".repeat(120),
            project_id: Some("payments".into()),
            rule_id: None,
            rule_rev: None,
        })
        .collect();
    let fitted_ov = overview("req-ov", wide).expect("overview must fit");
    let ov_wire = success("req-ov", &fitted_ov)
        .to_wire_text()
        .expect("serialize");
    assert!(ov_wire.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted_ov.notes_truncated);
}

#[test]
fn spec_sessarea_029_decision_overview_fits_wide_projects_and_recent_within_frame() {
    let wide = wide_overview(None);
    let fitted = overview("req-overview-all", wide).expect("unfiltered overview should fit");
    let wire = success("req-overview-all", &fitted).to_wire_text().unwrap();
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted.truncated);
    assert_eq!(fitted.days.len(), 14);
    assert_eq!(fitted.totals.decided, 140);
    assert_eq!(fitted.totals.by_you, 120);
    assert_eq!(fitted.totals.by_helper, 20);
    assert_eq!(fitted.totals.against, 15);
    assert_eq!(fitted.totals.sent_back, 7);
    assert!(!fitted.projects.is_empty());
    assert!(!fitted.recent.is_empty());
    assert!(fitted.projects.len() < 256 || fitted.recent.len() < 20);

    let filtered = wide_overview(Some("proj-250"));
    let fitted_filtered =
        overview("req-overview-proj", filtered).expect("filtered overview should fit");
    let wire_filtered = success("req-overview-proj", &fitted_filtered)
        .to_wire_text()
        .unwrap();
    assert!(wire_filtered.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted_filtered.truncated);
    assert_eq!(fitted_filtered.project_id.as_deref(), Some("proj-250"));
    assert_eq!(fitted_filtered.days.len(), 14);
    assert_eq!(fitted_filtered.totals.decided, 140);
    assert!(fitted_filtered
        .projects
        .iter()
        .any(|project| project.project_id == "proj-250"));
    assert!(!fitted_filtered.recent.is_empty());

    let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
    assert_eq!(
        overview(&huge_id, wide_overview(None)).err(),
        Some(SharedRefusal::TooLarge)
    );
}
