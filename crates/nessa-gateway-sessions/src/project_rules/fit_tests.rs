use nessa_contract_sessions::shapes::{
    ProjectRuleHistoryEntry, ProjectRuleProposal, ProjectRuleRecord, ProjectRuleSource,
    ProjectsChangeRuleResult, ProjectsListRulesResult,
};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

use super::{change, rules};

fn success<T: serde::Serialize>(frame: &str, answer: &T) -> OutgoingMessage {
    ResponseFrame::success(frame, answer)
        .map(OutgoingMessage::Response)
        .unwrap()
}

fn rule_with_history(index: usize, history_len: usize, text_len: usize) -> ProjectRuleRecord {
    let statement = format!("r{index:02}-{}", "x".repeat(text_len.saturating_sub(4)));
    let history = (history_len > 0).then(|| {
        (1..=history_len as u64)
            .map(|rev| ProjectRuleHistoryEntry {
                revision: rev,
                action: if rev == 1 {
                    "confirm".into()
                } else {
                    "edit".into()
                },
                actor: "owner".into(),
                at_ms: 1_700_000_000_000 + rev * 1_000,
                text: format!(
                    "r{index:02}-v{rev:02}-{}",
                    "h".repeat(text_len.saturating_sub(8))
                ),
            })
            .collect()
    });
    ProjectRuleRecord {
        rule_id: format!("rul_{index:02}"),
        project_id: "payments".into(),
        text: statement,
        state: "confirmed".into(),
        revision: (history_len.max(1)) as u64,
        source: ProjectRuleSource {
            kind: "manual".into(),
            label: "Project rule".into(),
            ask_id: None,
            assumption: None,
            vision_url: None,
            content_hash: None,
        },
        updated_at_ms: 1_700_000_100_000,
        history,
    }
}

#[test]
fn spec_sessarea_029_project_rules_fits_rich_history_and_worst_case_within_frame() {
    let small = ProjectsListRulesResult {
        project_id: "payments".into(),
        items: vec![rule_with_history(0, 3, 40)],
        proposals: vec![ProjectRuleProposal {
            proposal_id: "prp_00".into(),
            project_id: "payments".into(),
            text: "Keep retries idempotent".into(),
            proposer: "decision-helper".into(),
            source: ProjectRuleSource {
                kind: "decision_ask".into(),
                label: "Proposed".into(),
                ask_id: None,
                assumption: None,
                vision_url: None,
                content_hash: None,
            },
            rule_id: Some("rul_00".into()),
            base_revision: 3,
            stale: false,
            created_at_ms: 1_700_000_200_000,
        }],
        truncated: false,
    };
    let fitted_small = rules("req-rules-small", small).expect("small response fits completely");
    assert!(!fitted_small.truncated);
    assert_eq!(fitted_small.items.len(), 1);
    assert_eq!(
        fitted_small.items[0]
            .history
            .as_ref()
            .map(|h| h.iter().map(|e| e.revision).collect::<Vec<_>>()),
        Some(vec![1, 2, 3])
    );
    assert_eq!(fitted_small.proposals.len(), 1);

    let four_rules_full_history = ProjectsListRulesResult {
        project_id: "payments".into(),
        items: (0..4).map(|i| rule_with_history(i, 64, 240)).collect(),
        proposals: Vec::new(),
        truncated: false,
    };
    let raw_len = success("req-rules-4x64", &four_rules_full_history)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(raw_len > MAX_PAYLOAD_BYTES as usize);

    let fitted_4x64 = rules("req-rules-4x64", four_rules_full_history)
        .expect("4x64 rules with 240B history fits within frame");
    let wire_4x64 = success("req-rules-4x64", &fitted_4x64)
        .to_wire_text()
        .unwrap();
    assert!(wire_4x64.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted_4x64.truncated);
    assert_eq!(fitted_4x64.items.len(), 4);
    for rule in &fitted_4x64.items {
        let history = rule
            .history
            .as_ref()
            .expect("every rule keeps recent history entries");
        assert!(!history.is_empty());
        assert_eq!(history.last().map(|e| e.revision), Some(64));
        assert!(history
            .windows(2)
            .all(|pair| pair[0].revision + 1 == pair[1].revision));
    }

    let single_rule_full_history = ProjectsListRulesResult {
        project_id: "payments".into(),
        items: vec![rule_with_history(0, 64, 240)],
        proposals: Vec::new(),
        truncated: false,
    };
    let fitted_single = rules("req-rules-single", single_rule_full_history)
        .expect("single rule with 64 history entries fits completely");
    assert!(!fitted_single.truncated);
    assert_eq!(
        fitted_single.items[0].history.as_ref().map(Vec::len),
        Some(64)
    );
    assert!(
        success("req-rules-single", &fitted_single)
            .to_wire_text()
            .unwrap()
            .len()
            <= MAX_PAYLOAD_BYTES as usize
    );

    let worst_case = ProjectsListRulesResult {
        project_id: "payments".into(),
        items: (0..64).map(|i| rule_with_history(i, 64, 240)).collect(),
        proposals: (0..64)
            .map(|i| ProjectRuleProposal {
                proposal_id: format!("prp_{i:02}"),
                project_id: "payments".into(),
                text: "p".repeat(240),
                proposer: "a".repeat(128),
                source: ProjectRuleSource {
                    kind: "decision_ask".into(),
                    label: "Proposed".into(),
                    ask_id: None,
                    assumption: None,
                    vision_url: None,
                    content_hash: None,
                },
                rule_id: Some(format!("rul_{i:02}")),
                base_revision: 64,
                stale: false,
                created_at_ms: 1_700_000_200_000,
            })
            .collect(),
        truncated: false,
    };
    let fitted_worst = rules("req-rules-64x64", worst_case)
        .expect("worst-case 64x64 rules and 64 proposals fits within frame");
    let wire_worst = success("req-rules-64x64", &fitted_worst)
        .to_wire_text()
        .unwrap();
    assert!(wire_worst.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted_worst.truncated);
    assert!(!fitted_worst.items.is_empty());
    assert!(!fitted_worst.proposals.is_empty());

    let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
    assert_eq!(
        rules(
            &huge_id,
            ProjectsListRulesResult {
                project_id: "payments".into(),
                items: Vec::new(),
                proposals: Vec::new(),
                truncated: false,
            },
        )
        .err(),
        Some(SharedRefusal::TooLarge)
    );
}

fn escaped_rule_with_history(history_len: usize) -> ProjectRuleRecord {
    let escaped_text = "\"".repeat(240);
    let escaped_actor = "\\".repeat(256);
    let history = (history_len > 0).then(|| {
        (1..=history_len as u64)
            .map(|rev| ProjectRuleHistoryEntry {
                revision: rev,
                action: if rev == 1 {
                    "confirm".into()
                } else {
                    "edit".into()
                },
                actor: escaped_actor.clone(),
                at_ms: 1_700_000_000_000 + rev * 1_000,
                text: escaped_text.clone(),
            })
            .collect()
    });
    ProjectRuleRecord {
        rule_id: format!("rul_{}", "q".repeat(60)),
        project_id: "payments".into(),
        text: escaped_text,
        state: "confirmed".into(),
        revision: history_len.max(1) as u64,
        source: ProjectRuleSource {
            kind: "decision_ask".into(),
            label: "\"".repeat(120),
            ask_id: Some("a".repeat(64)),
            assumption: Some(0),
            vision_url: Some(format!("https://example.com/{}", "v".repeat(200))),
            content_hash: Some("c".repeat(64)),
        },
        updated_at_ms: 1_700_000_100_000,
        history,
    }
}

#[test]
fn spec_sessarea_029_rule_change_fits_escaped_history_within_frame() {
    let small = ProjectsChangeRuleResult {
        project_id: "payments".into(),
        rule: Some(rule_with_history(0, 3, 40)),
        proposal: None,
        ask_id: None,
        truncated: false,
    };
    let fitted_small = change("req-change-small", small).expect("small projects.changeRule fits");
    assert!(!fitted_small.truncated);
    assert_eq!(
        fitted_small
            .rule
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .map(|h| h.iter().map(|e| e.revision).collect::<Vec<_>>()),
        Some(vec![1, 2, 3])
    );
    assert!(
        success("req-change-small", &fitted_small)
            .to_wire_text()
            .unwrap()
            .len()
            <= MAX_PAYLOAD_BYTES as usize
    );

    let escaped_edit = ProjectsChangeRuleResult {
        project_id: "payments".into(),
        rule: Some(escaped_rule_with_history(64)),
        proposal: None,
        ask_id: None,
        truncated: false,
    };
    let raw_edit_len = success("req-change-edit", &escaped_edit)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(raw_edit_len > MAX_PAYLOAD_BYTES as usize);

    let fitted_edit =
        change("req-change-edit", escaped_edit).expect("escaped 64-history edit fits within frame");
    assert!(fitted_edit.truncated);
    let wire_edit_len = success("req-change-edit", &fitted_edit)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(wire_edit_len <= MAX_PAYLOAD_BYTES as usize);
    let edit_history = fitted_edit
        .rule
        .as_ref()
        .and_then(|r| r.history.as_ref())
        .expect("escaped edit keeps newest history suffix");
    assert!(!edit_history.is_empty());
    assert!(edit_history.len() < 64);
    assert_eq!(edit_history.last().map(|e| e.revision), Some(64));
    assert!(edit_history
        .windows(2)
        .all(|pair| pair[0].revision + 1 == pair[1].revision));

    let max_request_id = "\u{0001}".repeat(256);
    let escaped_confirm = ProjectsChangeRuleResult {
        project_id: "payments".into(),
        rule: Some(escaped_rule_with_history(64)),
        proposal: Some(ProjectRuleProposal {
            proposal_id: format!("prp_{}", "p".repeat(60)),
            project_id: "payments".into(),
            text: "\"".repeat(240),
            proposer: "\\".repeat(256),
            source: ProjectRuleSource {
                kind: "decision_ask".into(),
                label: "\"".repeat(120),
                ask_id: Some("a".repeat(64)),
                assumption: Some(0),
                vision_url: Some(format!("https://example.com/{}", "v".repeat(200))),
                content_hash: Some("c".repeat(64)),
            },
            rule_id: Some(format!("rul_{}", "q".repeat(60))),
            base_revision: 63,
            stale: false,
            created_at_ms: 1_700_000_200_000,
        }),
        ask_id: None,
        truncated: false,
    };
    let raw_confirm_len = success(&max_request_id, &escaped_confirm)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(raw_confirm_len > MAX_PAYLOAD_BYTES as usize);

    let fitted_confirm = change(&max_request_id, escaped_confirm)
        .expect("escaped 64-history confirm with proposal and max request_id fits");
    assert!(fitted_confirm.truncated);
    let wire_confirm_len = success(&max_request_id, &fitted_confirm)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(wire_confirm_len <= MAX_PAYLOAD_BYTES as usize);
    assert!(fitted_confirm.proposal.is_some());
    let confirm_history = fitted_confirm
        .rule
        .as_ref()
        .and_then(|r| r.history.as_ref())
        .expect("escaped confirm keeps newest history suffix");
    assert!(!confirm_history.is_empty());
    assert!(confirm_history.len() < 64);
    assert_eq!(confirm_history.last().map(|e| e.revision), Some(64));
    assert!(confirm_history
        .windows(2)
        .all(|pair| pair[0].revision + 1 == pair[1].revision));

    let boundary_result = ProjectsChangeRuleResult {
        project_id: "payments".into(),
        rule: Some(rule_with_history(0, 3, 40)),
        proposal: None,
        ask_id: None,
        truncated: false,
    };
    let boundary_base_len = success("req-b", &boundary_result)
        .to_wire_text()
        .unwrap()
        .len();
    let one_byte_over_id =
        "b".repeat((MAX_PAYLOAD_BYTES as usize) - boundary_base_len + "req-b".len() + 1);
    let fitted_boundary = change(&one_byte_over_id, boundary_result)
        .expect("one-byte-over history trims oldest entry and discloses truncation");
    assert!(fitted_boundary.truncated);
    assert_eq!(
        fitted_boundary
            .rule
            .as_ref()
            .and_then(|r| r.history.as_ref())
            .map(|h| h.iter().map(|e| e.revision).collect::<Vec<_>>()),
        Some(vec![2, 3])
    );
    assert!(
        success(&one_byte_over_id, &fitted_boundary)
            .to_wire_text()
            .unwrap()
            .len()
            <= MAX_PAYLOAD_BYTES as usize
    );

    let mut tight_base_rule = escaped_rule_with_history(64);
    tight_base_rule.history = None;
    let tight_base_len = success(
        "req-tight",
        &ProjectsChangeRuleResult {
            project_id: "payments".into(),
            rule: Some(tight_base_rule),
            proposal: None,
            ask_id: None,
            truncated: true,
        },
    )
    .to_wire_text()
    .unwrap()
    .len();
    let tight_id = "z".repeat((MAX_PAYLOAD_BYTES as usize) - tight_base_len + "req-tight".len());
    let zero_history = change(
        &tight_id,
        ProjectsChangeRuleResult {
            project_id: "payments".into(),
            rule: Some(escaped_rule_with_history(64)),
            proposal: None,
            ask_id: None,
            truncated: false,
        },
    )
    .expect("projects.changeRule drops all history when zero entries fit");
    assert!(zero_history.truncated);
    assert!(zero_history
        .rule
        .as_ref()
        .and_then(|r| r.history.as_ref())
        .is_none());
    assert_eq!(
        success(&tight_id, &zero_history)
            .to_wire_text()
            .unwrap()
            .len(),
        MAX_PAYLOAD_BYTES as usize
    );

    let huge_id = "x".repeat(MAX_PAYLOAD_BYTES as usize);
    assert_eq!(
        change(
            &huge_id,
            ProjectsChangeRuleResult {
                project_id: "payments".into(),
                rule: Some(rule_with_history(0, 3, 40)),
                proposal: None,
                ask_id: None,
                truncated: false,
            },
        )
        .err(),
        Some(SharedRefusal::TooLarge)
    );
}
