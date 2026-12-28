use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;

use super::{stored, DurableBrowserAudit};
use crate::application::{
    BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, ConversationCaller, ReviewChoice,
};
use nessa_auth_ports::application::ports::Clock;

#[test]
fn spec_bread_005_a_tab_card_keeps_every_site_it_asked_about() {
    let sites: Vec<String> = (0..40).map(|n| format!("site{n}.example")).collect();
    let record = BrowserAuditRecord {
        operation_id: "call".into(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "surface".into(),
            action_id: "call".into(),
            person: None,
        },
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "turn-1".into(),
        call: "call".into(),
        tool: "browser_tabs".into(),
        tab: None,
        site: None,
        policies: Vec::new(),
        basis: None,
        outcome: BrowserAuditOutcome::ReviewAsked {
            sites: sites.clone(),
        },
    };
    let row = stored(&record);
    let kept: Vec<String> = serde_json::from_value(row["outcome"]["sites"].clone()).unwrap();
    assert_eq!(kept, sites);
    assert_eq!(row["outcome"]["sitesAsked"], 40);
}

struct Ticking(std::sync::atomic::AtomicU64);

impl Clock for Ticking {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    }
}

fn act_record(outcome: BrowserAuditOutcome) -> BrowserAuditRecord {
    BrowserAuditRecord {
        operation_id: "call".into(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "surface".into(),
            action_id: "call".into(),
            person: None,
        },
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "turn-1".into(),
        call: "call".into(),
        tool: "browser_act".into(),
        tab: Some("web:1".into()),
        site: Some("wiki.test".into()),
        policies: Vec::new(),
        basis: None,
        outcome,
    }
}

#[tokio::test]
async fn spec_bridge_003_a_retry_of_the_same_call_keeps_the_first_outcome_and_its_own_rows() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("browser");
    let audit = DurableBrowserAudit::new(
        root.clone(),
        std::sync::Arc::new(Ticking(std::sync::atomic::AtomicU64::new(1))),
    )
    .unwrap();
    audit
        .record(act_record(BrowserAuditOutcome::Requested))
        .await
        .unwrap();
    audit
        .record(act_record(BrowserAuditOutcome::NotStarted {
            code: "request_in_flight".into(),
        }))
        .await
        .unwrap();
    audit
        .record(act_record(BrowserAuditOutcome::Delivered))
        .await
        .unwrap();
    audit
        .record(act_record(BrowserAuditOutcome::Requested))
        .await
        .unwrap();
    audit
        .record(act_record(BrowserAuditOutcome::Replayed {
            stored: "delivered".into(),
        }))
        .await
        .unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(names.iter().any(|name| name.ends_with("-not-started.json")));
    assert!(names.iter().any(|name| name.ends_with("-outcome.json")));
    assert!(names.iter().any(|name| name.ends_with("-replayed.json")));
}

#[tokio::test]
async fn spec_bridge_003_a_retry_after_a_refusal_keeps_both_outcomes() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("browser");
    let audit = DurableBrowserAudit::new(
        root.clone(),
        std::sync::Arc::new(Ticking(std::sync::atomic::AtomicU64::new(1))),
    )
    .unwrap();
    for outcome in [
        BrowserAuditOutcome::Requested,
        BrowserAuditOutcome::Refused {
            code: "browser_unavailable".into(),
        },
        BrowserAuditOutcome::Requested,
        BrowserAuditOutcome::Delivered,
        BrowserAuditOutcome::Delivered,
    ] {
        audit.record(act_record(outcome)).await.unwrap();
    }
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 3, "{names:?}");
    let second = names
        .iter()
        .find(|name| name.ends_with("-outcome-2.json"))
        .unwrap();
    let row: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(second)).unwrap()).unwrap();
    assert_eq!(row["outcome"]["outcome"], "delivered");
}

#[tokio::test]
async fn spec_devrun_010_each_step_of_the_browser_is_told_once_without_its_sites() {
    let folder = tempfile::tempdir().unwrap();
    let audit = DurableBrowserAudit::new(
        folder.path().join("browser"),
        std::sync::Arc::new(Ticking(std::sync::atomic::AtomicU64::new(1))),
    )
    .unwrap();
    let code = || "browser_unavailable".to_owned();
    let steps = [
        (BrowserAuditOutcome::Requested, "browser.use_requested"),
        (
            BrowserAuditOutcome::ReviewAsked {
                sites: vec!["wiki.test".into(), "bank.test".into()],
            },
            "browser.asking_person sites=2",
        ),
        (
            BrowserAuditOutcome::Reviewed {
                choice: ReviewChoice::Denied,
                cause: None,
                answerer: None,
                rule: None,
            },
            "browser.person_answered answer=denied",
        ),
        (BrowserAuditOutcome::Granted, "browser.use_allowed"),
        (
            BrowserAuditOutcome::NotStarted { code: code() },
            "browser.not_started failure=browser_unavailable",
        ),
        (
            BrowserAuditOutcome::Replayed {
                stored: "delivered".into(),
            },
            "browser.answered_as_before",
        ),
        (BrowserAuditOutcome::Delivered, "browser.used"),
        (
            BrowserAuditOutcome::Refused { code: code() },
            "browser.use_refused failure=browser_unavailable",
        ),
        (
            BrowserAuditOutcome::Unconfirmed {
                code: "Wiki said no".into(),
            },
            "browser.use_unconfirmed failure=browser_refused",
        ),
    ];
    let unanswered = [
        (
            ReviewChoice::Ended,
            "expired",
            "browser.ask_ended cause=expired",
        ),
        (
            ReviewChoice::NotShown,
            "not_opened",
            "browser.ask_not_shown cause=not_opened",
        ),
    ];
    let told = nessa_telemetry::testing::told_lines_in(async {
        for (choice, cause, _) in unanswered {
            let mut ended = act_record(BrowserAuditOutcome::Reviewed {
                choice,
                cause: Some(cause),
                answerer: None,
                rule: None,
            });
            ended.operation_id = cause.into();
            audit.record(ended).await.unwrap();
        }
        for (outcome, _) in &steps {
            audit.record(act_record(outcome.clone())).await.unwrap();
            audit.record(act_record(outcome.clone())).await.unwrap();
        }
    })
    .await;
    let of = "tool=browser_act conversation=00000000-0000-4000-8000-000000000001 turn=turn-1";
    let lines = unanswered.map(|(_, _, line)| line).into_iter();
    let lines = lines.chain(steps.iter().map(|(_, line)| *line));
    let expected: Vec<_> = lines.map(|line| format!("{line} {of}")).collect();
    assert_eq!(told, expected);
}
