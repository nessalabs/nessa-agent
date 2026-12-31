use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::permissions::{RuleSubject, TurnStanding};
use nessa_agent_ports::agent_execution::permissions::{
    ActionContext, ApprovalRuleReference, IdlePermissionRules, PermissionCaller, PermissionRules,
    RememberError, RememberRequest, SettledRule,
};
use nessa_browser_contracts::bridge::PageFault;
use nessa_browser_contracts::identity::{DocumentToken, RequestId, TabId};
use nessa_browser_contracts::page::PageUrl;
use nessa_timer::{Moment, Sleep, Timer};
use tokio::sync::watch;

use super::{
    BrowserActs, BrowserEffect, BrowserSiteSet, BrowserTool, GrantInitiator, RulePrincipal, Site,
};
use crate::application::{
    AuditedBasis, BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, BrowserCardAnswer,
    BrowserDecision, BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview, BrowserUse,
    CardAnswerer, ChatAccessNow, ConversationCaller, ConversationFuture, ReviewChoice,
};
use crate::domain::{AgentAccess, ChatAccess};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;

#[derive(Default)]
struct RecordingAudit {
    rows: std::sync::Mutex<Vec<BrowserAuditRecord>>,
    fail_granted: std::sync::atomic::AtomicBool,
}

impl BrowserAudit for RecordingAudit {
    fn record(&self, record: BrowserAuditRecord) -> ConversationFuture<'_, ()> {
        if record.outcome == BrowserAuditOutcome::Granted
            && self.fail_granted.load(Ordering::SeqCst)
        {
            return Box::pin(async { Err(crate::application::ConversationError::Audit) });
        }
        self.rows.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

struct Modes {
    modes: std::sync::Mutex<Vec<ChatAccess>>,
}

impl ChatAccessNow for Modes {
    fn mode(&self) -> ConversationFuture<'_, ChatAccess> {
        let mut modes = self.modes.lock().unwrap();
        let mode = if modes.len() > 1 {
            modes.remove(0)
        } else {
            modes[0]
        };
        Box::pin(async move { Ok(mode) })
    }
}

struct Host {
    acts: Arc<BrowserActs>,
    audit: Arc<RecordingAudit>,
    access: Modes,
}

impl std::ops::Deref for Host {
    type Target = BrowserActs;
    fn deref(&self) -> &BrowserActs {
        &self.acts
    }
}

impl Host {
    fn of(acts: impl FnOnce(Arc<dyn BrowserAudit>) -> BrowserActs) -> Self {
        let audit = Arc::new(RecordingAudit::default());
        Self {
            acts: Arc::new(acts(Arc::clone(&audit) as Arc<dyn BrowserAudit>)),
            audit,
            access: Modes {
                modes: std::sync::Mutex::new(vec![ChatAccess::Full]),
            },
        }
    }

    fn with_modes(self, modes: Vec<ChatAccess>) -> Self {
        *self.access.modes.lock().unwrap() = modes;
        self
    }

    async fn perform(
        &self,
        effect: BrowserEffect,
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = BrowserCardAnswer>,
    ) -> Result<serde_json::Value, String> {
        self.failing(effect, stop, ask)
            .await
            .map_err(|failure| failure.code)
    }

    async fn failing(
        &self,
        effect: BrowserEffect,
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = BrowserCardAnswer>,
    ) -> Result<serde_json::Value, super::BrowserFailed> {
        self.acts.perform(effect, &self.access, stop, ask).await
    }

    fn audits(&self) -> Vec<BrowserAuditRecord> {
        self.audit.rows.lock().unwrap().clone()
    }
}

fn manual() -> Arc<Manual> {
    Arc::new(Manual {
        now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
    })
}

fn connect(policy: Arc<dyn BrowserPolicyEvaluator>, link: Arc<dyn super::EffectLink>) -> Host {
    Host::of(|audit| {
        BrowserActs::connected(policy, Arc::new(IdlePermissionRules), manual(), audit, link)
    })
}

struct Manual {
    now: std::sync::Mutex<Moment>,
}

impl Timer for Manual {
    fn now(&self) -> Moment {
        *self.now.lock().unwrap()
    }

    fn sleep_until(&self, _: Moment) -> Sleep {
        Box::pin(std::future::pending())
    }
}

struct AllowRules;

impl PermissionRules for AllowRules {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        let granted = ActionContext::new("owner", "surface", "request").unwrap();
        let reference = ApprovalRuleReference::new("rule-1", "1", granted).unwrap();
        Some(SettledRule::new(reference, PermissionEffect::Allow))
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        false
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: TurnStanding) {}
    fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        Err(RememberError::Refused)
    }
}

struct AskReview;

impl BrowserPolicyEvaluator for AskReview {
    fn use_browser(&self, _: BrowserUse<'_>) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Allow {
            rules: vec!["browser.use.on".to_owned()],
        })
    }
    fn skip_review(&self, _: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Refuse {
            rules: vec!["browser.skip_review.full".to_owned()],
        })
    }
}

struct FullSkips;

impl BrowserPolicyEvaluator for FullSkips {
    fn use_browser(&self, _: BrowserUse<'_>) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Allow {
            rules: vec!["browser.use.on".to_owned()],
        })
    }
    fn skip_review(&self, ask: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        let rules = vec!["browser.skip_review.full".to_owned()];
        Ok(if ask.mode == ChatAccess::Full {
            BrowserDecision::Allow { rules }
        } else {
            BrowserDecision::Refuse { rules }
        })
    }
}

struct AllowSkip;

impl BrowserPolicyEvaluator for AllowSkip {
    fn use_browser(&self, _: BrowserUse<'_>) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Allow {
            rules: vec!["fake.use".to_owned()],
        })
    }
    fn skip_review(&self, _: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Allow {
            rules: vec!["fake.skip".to_owned()],
        })
    }
}

fn answerer(principal: RulePrincipal) -> CardAnswerer {
    CardAnswerer {
        by: ActionContext::new("owner", "surface", "request").unwrap(),
        owner: principal == RulePrincipal::Owner,
    }
}

fn allow(principal: RulePrincipal) -> BrowserCardAnswer {
    BrowserCardAnswer::Allow {
        by: answerer(principal),
    }
}

fn deny() -> BrowserCardAnswer {
    BrowserCardAnswer::Deny {
        by: answerer(RulePrincipal::Owner),
    }
}

fn effect(id: &str, document: u64) -> BrowserEffect {
    BrowserEffect {
        tool: BrowserTool::Navigate,
        site: "wiki.corp.example".to_owned(),
        tab: TabId::from_number(1),
        document: DocumentToken::from_number(document),
        request: RequestId::parse(id).unwrap(),
        url: Some(PageUrl::parse("https://wiki.corp.example/a").unwrap()),
        batch: None,
        principal: RulePrincipal::Owner,
        workspace: "/work".to_owned(),
        source: "claude".to_owned(),
        initiator: GrantInitiator::new("owner", "surface", "request").unwrap(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "surface".to_owned(),
            action_id: id.to_owned(),
            person: None,
        },
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "turn-1".to_owned(),
        call: id.to_owned(),
    }
}

fn host(policy: Arc<dyn BrowserPolicyEvaluator>, rules: Arc<dyn PermissionRules>) -> Host {
    let host = Host::of(|audit| BrowserActs::new(policy, rules, manual(), audit));
    host.set_sites(BrowserSiteSet {
        access: AgentAccess::On,
        gateway_local: true,
        allowed: vec![Site::parse("wiki.corp.example").unwrap()],
        revision: 4,
    });
    host.insert_tab(TabId::from_number(1), DocumentToken::from_number(1));
    host
}

fn ask_review() -> Arc<dyn BrowserPolicyEvaluator> {
    Arc::new(AskReview)
}

async fn run(
    host: &Host,
    effect: BrowserEffect,
    answer: BrowserCardAnswer,
) -> Result<serde_json::Value, String> {
    let (_tx, mut stop) = watch::channel(false);
    host.perform(effect, &mut stop, async move { answer }).await
}

#[tokio::test]
async fn spec_bact_005_the_card_asks_and_a_skip_or_rule_runs_without_it() {
    let asked = Arc::new(AtomicUsize::new(0));
    let asked_host = host(ask_review(), Arc::new(IdlePermissionRules));
    let count = Arc::clone(&asked);
    let (_tx, mut stop) = watch::channel(false);
    let allowed = asked_host
        .perform(effect("full", 1), &mut stop, async move {
            count.fetch_add(1, Ordering::SeqCst);
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap();
    assert_eq!(allowed["outcome"], "ok");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(asked_host.runs(), 1);
    assert!(asked_host
        .audits()
        .iter()
        .any(|row| row.outcome == BrowserAuditOutcome::Delivered
            && row.basis == Some(AuditedBasis::Card)));

    let count = Arc::clone(&asked);
    let (_tx, mut stop) = watch::channel(false);
    let denied = asked_host
        .perform(effect("deny", 1), &mut stop, async move {
            count.fetch_add(1, Ordering::SeqCst);
            deny()
        })
        .await
        .unwrap();
    assert_eq!(denied["outcome"], "denied");
    assert_eq!(denied["asked"], "denied");
    assert_eq!(asked_host.runs(), 1);
    assert_eq!(asked.load(Ordering::SeqCst), 2);

    let again = run(&asked_host, effect("full", 1), allow(RulePrincipal::Owner))
        .await
        .unwrap();
    assert_eq!(again["outcome"], "ok");
    assert_eq!(asked_host.runs(), 1);
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert!(asked_host.audits().iter().any(|row| row.outcome
        == BrowserAuditOutcome::Replayed {
            stored: "delivered".to_owned()
        }));

    for (skipping, basis) in [
        (
            host(Arc::new(AllowSkip), Arc::new(IdlePermissionRules)),
            AuditedBasis::AccessLevel {
                mode: ChatAccess::Full,
            },
        ),
        (
            host(ask_review(), Arc::new(AllowRules)),
            AuditedBasis::Rule {
                rule_id: "rule-1".to_owned(),
            },
        ),
    ] {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        let (_tx, mut stop) = watch::channel(false);
        let ran = skipping
            .perform(effect("skip", 1), &mut stop, async move {
                seen.fetch_add(1, Ordering::SeqCst);
                deny()
            })
            .await
            .unwrap();
        assert_eq!(ran["outcome"], "ok");
        assert_eq!(count.load(Ordering::SeqCst), 0);
        assert_eq!(skipping.runs(), 1);
        let rows = skipping.audits();
        assert!(rows
            .iter()
            .all(|row| !matches!(row.outcome, BrowserAuditOutcome::Reviewed { .. })));
        let granted = rows
            .iter()
            .find(|row| row.outcome == BrowserAuditOutcome::Granted)
            .unwrap();
        assert_eq!(granted.basis, Some(basis));
    }
}

#[tokio::test]
async fn spec_bridge_002_an_action_that_skipped_its_card_stops_when_the_chat_moves_to_ask() {
    let host = host(Arc::new(FullSkips), Arc::new(IdlePermissionRules))
        .with_modes(vec![ChatAccess::Full, ChatAccess::Ask]);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let (_tx, mut stop) = watch::channel(false);
    let refused = host
        .perform(effect("moved", 1), &mut stop, async move {
            count.fetch_add(1, Ordering::SeqCst);
            allow(RulePrincipal::Owner)
        })
        .await;
    assert_eq!(refused.unwrap_err(), "mode_changed");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    assert_eq!(host.runs(), 0);
    assert!(host.audits().iter().any(|row| row.outcome
        == BrowserAuditOutcome::Refused {
            code: "mode_changed".to_owned()
        }));
    let phases: Vec<_> = host.audits().into_iter().map(|row| row.outcome).collect();
    let granted = phases
        .iter()
        .position(|outcome| *outcome == BrowserAuditOutcome::Granted)
        .unwrap();
    assert!(matches!(
        phases.get(granted + 1),
        Some(BrowserAuditOutcome::Refused { .. })
    ));
}

#[tokio::test]
async fn a_stop_after_the_person_allowed_does_not_run() {
    let host = host(ask_review(), Arc::new(IdlePermissionRules));
    let (tx, mut stop) = watch::channel(false);
    let outcome = host
        .perform(effect("late-stop", 1), &mut stop, async move {
            tx.send(true).unwrap();
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(host.runs(), 0);
    assert!(host.audits().iter().any(|row| row.outcome
        == BrowserAuditOutcome::Refused {
            code: "stopped".to_owned()
        }));
}

#[tokio::test]
async fn spec_bridge_003_an_action_whose_basis_cannot_be_recorded_does_not_run() {
    let host = host(Arc::new(AllowSkip), Arc::new(IdlePermissionRules));
    host.audit.fail_granted.store(true, Ordering::SeqCst);
    let refused = run(&host, effect("unrecorded", 1), deny()).await;
    assert_eq!(refused.unwrap_err(), "audit_failed");
    assert_eq!(host.runs(), 0);
    let again = run(&host, effect("unrecorded", 1), deny()).await;
    assert_eq!(again.unwrap_err(), "audit_failed");
    assert_eq!(host.runs(), 0);
}

#[tokio::test]
async fn spec_browser_038_an_always_allow_that_was_not_kept_folds_as_once() {
    let acts = host(ask_review(), Arc::new(IdlePermissionRules));
    let ran = run(
        &acts,
        effect("unkept", 1),
        BrowserCardAnswer::AllowSite {
            by: answerer(RulePrincipal::Owner),
        },
    )
    .await
    .unwrap();
    assert_eq!(ran["outcome"], "ok");
    assert_eq!(
        ran["asked"], "allowed_once",
        "the next call asks again, so the result must not say always"
    );
}

#[tokio::test]
async fn spec_browser_038_a_failure_after_the_answer_keeps_the_answer() {
    let acts = host(ask_review(), Arc::new(IdlePermissionRules));
    let (_tx, mut stop) = watch::channel(false);
    let failed = acts
        .failing(effect("revoked", 1), &mut stop, async {
            acts.set_sites(BrowserSiteSet {
                access: AgentAccess::Off,
                gateway_local: true,
                allowed: Vec::new(),
                revision: 5,
            });
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap_err();
    assert_eq!(acts.runs(), 0);
    assert_eq!(failed.asked, Some("allowed_once"));
    assert_eq!(failed.site.as_deref(), Some("wiki.corp.example"));
}

type Kept = (String, Option<String>, String, String);

struct KeepRules {
    kept: std::sync::Mutex<Vec<Kept>>,
}

impl PermissionRules for KeepRules {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        None
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        true
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: TurnStanding) {}
    fn remember(&self, ask: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        let RuleSubject::Site { tool, site } = ask.about else {
            return Err(RememberError::Refused);
        };
        self.kept.lock().unwrap().push((
            tool.to_owned(),
            Some(site.to_owned()),
            ask.workspace.to_owned(),
            ask.source.to_owned(),
        ));
        let reference = ApprovalRuleReference::new("rule-2", "1", ask.granted_by.clone()).unwrap();
        Ok(SettledRule::new(reference, PermissionEffect::Allow))
    }
}

#[tokio::test]
async fn spec_bact_006_always_allow_keeps_this_tool_on_this_site() {
    let rules = Arc::new(KeepRules {
        kept: std::sync::Mutex::new(Vec::new()),
    });
    let acts = host(ask_review(), Arc::clone(&rules) as Arc<dyn PermissionRules>);
    let ran = run(
        &acts,
        effect("keep", 1),
        BrowserCardAnswer::AllowSite {
            by: answerer(RulePrincipal::Owner),
        },
    )
    .await
    .unwrap();
    assert_eq!(ran["outcome"], "ok");
    assert_eq!(
        ran["asked"], "allowed_always",
        "the result says how the card was answered"
    );
    let kept = rules.kept.lock().unwrap().clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0, "browser_navigate");
    assert_eq!(kept[0].2, "/work");
    assert_eq!(kept[0].3, "claude");
    assert_eq!(kept[0].1.as_deref(), Some("wiki.corp.example"));
    let answered = acts
        .audits()
        .into_iter()
        .find_map(|row| match row.outcome {
            BrowserAuditOutcome::Reviewed {
                choice,
                answerer,
                rule,
                ..
            } => Some((choice, answerer, rule)),
            _ => None,
        })
        .unwrap();
    assert_eq!(answered.0, ReviewChoice::AllowedAlways);
    assert_eq!(answered.1.unwrap().principal, "owner");
    assert_eq!(answered.2, Some(Ok(())));
}

#[tokio::test]
async fn spec_bact_001_a_passed_deadline_does_not_run_a_wrong_document() {
    let host = host(ask_review(), Arc::new(IdlePermissionRules));
    host.set_budget(Duration::ZERO);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let (_tx, mut stop) = watch::channel(false);
    let outcome = host
        .perform(effect("late", 9), &mut stop, async move {
            count.fetch_add(1, Ordering::SeqCst);
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    assert_eq!(host.runs(), 0);
    let again = run(&host, effect("late", 9), allow(RulePrincipal::Owner))
        .await
        .unwrap();
    assert_eq!(again["outcome"], "unconfirmed");
    assert_eq!(host.runs(), 0);
}

#[tokio::test]
async fn spec_browser_038_an_answer_after_the_deadline_folds_as_ended() {
    let clock = manual();
    let moved = Arc::clone(&clock);
    let host = Host::of(|audit| {
        BrowserActs::new(ask_review(), Arc::new(IdlePermissionRules), clock, audit)
    });
    host.set_sites(BrowserSiteSet {
        access: AgentAccess::On,
        gateway_local: true,
        allowed: vec![Site::parse("wiki.corp.example").unwrap()],
        revision: 4,
    });
    host.insert_tab(TabId::from_number(1), DocumentToken::from_number(1));
    let (_tx, mut stop) = watch::channel(false);
    let outcome = host
        .perform(effect("late-answer", 1), &mut stop, async move {
            *moved.now.lock().unwrap() =
                Moment::from_origin(super::APP_REVIEW_DEADLINE + Duration::from_secs(1));
            BrowserCardAnswer::AllowSite {
                by: answerer(RulePrincipal::Owner),
            }
        })
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(
        outcome["asked"], "ended",
        "no rule was saved and nothing ran"
    );
    assert_eq!(host.runs(), 0);
}

#[tokio::test]
async fn spec_bact_002_a_document_mismatch_is_refused() {
    let host = host(ask_review(), Arc::new(IdlePermissionRules));
    let outcome = run(&host, effect("stale", 9), allow(RulePrincipal::Owner))
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "refused");
    assert_eq!(outcome["reason"], "document_mismatch");
    assert_eq!(host.runs(), 0);
    let again = run(&host, effect("stale", 9), deny()).await.unwrap();
    assert_eq!(again["reason"], "document_mismatch");
    assert_eq!(host.runs(), 0);
}

#[tokio::test]
async fn spec_bact_004_a_lost_effect_is_unconfirmed() {
    let host = host(ask_review(), Arc::new(IdlePermissionRules));
    host.lose_next(PageFault::After);
    let outcome = run(&host, effect("lost", 1), allow(RulePrincipal::Owner))
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(host.runs(), 1);
    assert!(host
        .audits()
        .iter()
        .any(|row| matches!(row.outcome, BrowserAuditOutcome::Unconfirmed { .. })));
    let again = run(&host, effect("lost", 1), allow(RulePrincipal::Owner))
        .await
        .unwrap();
    assert_eq!(again["outcome"], "unconfirmed");
    assert_eq!(host.runs(), 1);
}

#[tokio::test]
async fn a_second_call_with_the_same_request_does_not_run() {
    let host = Arc::new(host(ask_review(), Arc::new(IdlePermissionRules)));
    let other = Arc::clone(&host);
    let (_tx, mut stop) = watch::channel(false);
    let outcome = host
        .perform(effect("race", 1), &mut stop, async move {
            let (_tx, mut stop) = watch::channel(false);
            let again = other
                .perform(effect("race", 1), &mut stop, async {
                    allow(RulePrincipal::Owner)
                })
                .await;
            assert_eq!(again.unwrap_err(), "request_in_flight");
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "ok");
    assert_eq!(host.runs(), 1);
    let rows = host.audits();
    assert!(rows.iter().any(|row| row.outcome
        == BrowserAuditOutcome::NotStarted {
            code: "request_in_flight".to_owned()
        }));
    assert!(rows
        .iter()
        .any(|row| row.outcome == BrowserAuditOutcome::Delivered));
}

#[tokio::test]
async fn a_stop_before_the_page_is_unconfirmed() {
    let host = host(ask_review(), Arc::new(IdlePermissionRules));
    let (tx, mut stop) = watch::channel(true);
    let _ = tx;
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let outcome = host
        .perform(effect("stop", 9), &mut stop, async move {
            count.fetch_add(1, Ordering::SeqCst);
            allow(RulePrincipal::Owner)
        })
        .await
        .unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    assert_eq!(host.runs(), 0);
}

struct Scripted {
    access: nessa_browser_contracts::AgentAccessMode,
    allowed: bool,
    live: bool,
    fail: std::sync::Mutex<Option<super::EffectLinkFault>>,
    ops: std::sync::Mutex<Vec<String>>,
}

impl super::EffectLink for Scripted {
    fn exchange(&self, request: String) -> Result<String, super::EffectLinkFault> {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let op = value["op"].as_str().unwrap().to_owned();
        let id = value["id"].as_str().unwrap();
        self.ops.lock().unwrap().push(op.clone());
        if op == "navigate" || op == "act" {
            if let Some(fault) = self.fail.lock().unwrap().take() {
                return Err(fault);
            }
        }
        let site =
            nessa_browser_contracts::PublishedSite::parse("https://wiki.corp.example/a").unwrap();
        let document = DocumentToken::from_number(1);
        match op.as_str() {
            "policy" => Ok(nessa_browser_contracts::policy_line(
                id,
                &nessa_browser_contracts::PolicyReport {
                    access: self.access,
                    revision: 4,
                    allowed: self.allowed,
                },
            )),
            "view" => Ok(nessa_browser_contracts::view_line(
                id,
                &nessa_browser_contracts::ViewReport {
                    revision: 4,
                    view: self.live.then_some(nessa_browser_contracts::TabView {
                        residency: nessa_browser_contracts::lifecycle::TabResidency::Live,
                        document,
                    }),
                    site: self.live.then_some(site.clone()),
                },
            )),
            "navigate" => {
                let request = RequestId::parse(value["request"].as_str().unwrap()).unwrap();
                Ok(nessa_browser_contracts::navigate_line(
                    id,
                    &request,
                    &nessa_browser_contracts::NavigateReport::Loaded {
                        tab: TabId::from_number(1),
                        document: DocumentToken::from_number(2),
                        site,
                    },
                ))
            }
            "act" => {
                let request = RequestId::parse(value["request"].as_str().unwrap()).unwrap();
                Ok(nessa_browser_contracts::act_line(
                    id,
                    &request,
                    &nessa_browser_contracts::ActReport::Done { steps: 1 },
                ))
            }
            _ => Err(super::EffectLinkFault::Before),
        }
    }
}

struct OwnerOnly;

impl BrowserPolicyEvaluator for OwnerOnly {
    fn use_browser(
        &self,
        ask: crate::application::BrowserUse<'_>,
    ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        if ask.principal == RulePrincipal::Grant
            || !ask
                .allowed_sites
                .iter()
                .any(|site| site.as_str() == ask.site.as_str())
        {
            return Ok(BrowserDecision::Refuse {
                rules: vec!["browser.use.shared_chat".to_owned()],
            });
        }
        Ok(BrowserDecision::Allow {
            rules: vec!["browser.use.on".to_owned()],
        })
    }

    fn skip_review(
        &self,
        _: crate::application::BrowserReview,
    ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        Ok(BrowserDecision::Refuse {
            rules: vec!["browser.skip_review.full".to_owned()],
        })
    }
}

fn wired(scripted: Scripted) -> Host {
    connect(Arc::new(OwnerOnly), Arc::new(scripted))
}

fn scripted(
    access: nessa_browser_contracts::AgentAccessMode,
    allowed: bool,
    live: bool,
) -> Scripted {
    Scripted {
        access,
        allowed,
        live,
        fail: std::sync::Mutex::new(None),
        ops: std::sync::Mutex::new(Vec::new()),
    }
}

#[tokio::test]
async fn a_wired_navigation_strips_the_query_and_clears_the_tint() {
    let link = Arc::new(scripted(
        nessa_browser_contracts::AgentAccessMode::On,
        true,
        true,
    ));
    let host = connect(
        ask_review(),
        Arc::clone(&link) as Arc<dyn super::EffectLink>,
    );
    let mut call = effect("wired", 1);
    call.url = Some(PageUrl::parse("https://wiki.corp.example/a?token=secret#frag").unwrap());
    let mut signals = host.subscribe();
    let outcome = run(&host, call, allow(RulePrincipal::Owner)).await.unwrap();
    assert_eq!(outcome["outcome"], "ok");
    assert!(!outcome.to_string().contains("secret"), "{outcome}");
    assert!(!outcome.to_string().contains('?'), "{outcome}");
    assert_eq!(host.runs(), 1);
    assert!(host.active_tabs().is_empty());
    let first = signals.try_recv().unwrap();
    let second = signals.try_recv().unwrap();
    assert!(first.active);
    assert!(!second.active);
    assert!(link.ops.lock().unwrap().iter().any(|op| op == "navigate"));
    assert!(host
        .audits()
        .iter()
        .all(|row| !row.site.as_deref().unwrap_or("").contains('?')));
}

#[tokio::test]
async fn a_wired_act_runs_and_a_lost_answer_clears_the_tint() {
    let link = Arc::new(scripted(
        nessa_browser_contracts::AgentAccessMode::On,
        true,
        true,
    ));
    let host = connect(
        ask_review(),
        Arc::clone(&link) as Arc<dyn super::EffectLink>,
    );
    let mut call = effect("act-1", 1);
    call.tool = BrowserTool::Act;
    call.url = None;
    call.batch = Some(
        nessa_browser_contracts::ActBatch::try_new(
            vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
            false,
        )
        .unwrap(),
    );
    let mut signals = host.subscribe();
    let outcome = run(&host, call, allow(RulePrincipal::Owner)).await.unwrap();
    assert_eq!(outcome["outcome"], "ok");
    assert_eq!(outcome["steps"], 1);
    assert_eq!(host.runs(), 1);
    let _ = signals.try_recv();
    let _ = signals.try_recv();
    assert!(host.active_tabs().is_empty());
    *link.fail.lock().unwrap() = Some(super::EffectLinkFault::After);
    let mut lost = effect("act-2", 1);
    lost.tool = BrowserTool::Act;
    lost.url = None;
    lost.batch = Some(
        nessa_browser_contracts::ActBatch::try_new(
            vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
            false,
        )
        .unwrap(),
    );
    let mut signals = host.subscribe();
    let outcome = run(&host, lost, allow(RulePrincipal::Owner)).await.unwrap();
    assert_eq!(outcome["outcome"], "unconfirmed");
    assert_eq!(host.runs(), 1);
    assert!(host.active_tabs().is_empty());
    assert!(signals.try_recv().unwrap().active);
    assert!(!signals.try_recv().unwrap().active);
}

#[tokio::test]
async fn a_wired_host_refuses_off_denied_private_and_shared_without_running() {
    let off = wired(scripted(
        nessa_browser_contracts::AgentAccessMode::Off,
        true,
        true,
    ));
    let refused = run(&off, effect("off", 1), allow(RulePrincipal::Owner)).await;
    assert_eq!(refused.unwrap_err(), "browser_off");
    assert_eq!(off.runs(), 0);
    let denied = wired(scripted(
        nessa_browser_contracts::AgentAccessMode::On,
        false,
        true,
    ));
    let refused = run(&denied, effect("denied", 1), allow(RulePrincipal::Owner)).await;
    assert_eq!(refused.unwrap_err(), "host_denied");
    assert_eq!(denied.runs(), 0);
    let private = wired(scripted(
        nessa_browser_contracts::AgentAccessMode::On,
        true,
        false,
    ));
    let refused = run(&private, effect("private", 1), allow(RulePrincipal::Owner)).await;
    assert_eq!(refused.unwrap_err(), "unknown_tab");
    assert_eq!(private.runs(), 0);
    let shared_link = Arc::new(scripted(
        nessa_browser_contracts::AgentAccessMode::On,
        true,
        true,
    ));
    let shared = connect(
        Arc::new(OwnerOnly),
        Arc::clone(&shared_link) as Arc<dyn super::EffectLink>,
    );
    let mut call = effect("shared", 1);
    call.principal = RulePrincipal::Grant;
    let refused = run(&shared, call, allow(RulePrincipal::Owner)).await;
    assert_eq!(refused.unwrap_err(), "host_denied");
    assert_eq!(shared.runs(), 0);
    assert!(shared_link
        .ops
        .lock()
        .unwrap()
        .iter()
        .all(|op| op != "navigate" && op != "act"));
    let refused = run(&shared, effect("guest", 1), allow(RulePrincipal::Grant)).await;
    assert_eq!(refused.unwrap_err(), "host_denied");
    assert_eq!(shared.runs(), 0);
}

#[test]
fn lagging_agent_tabs_broadcast_wakes_as_changed() {
    use tokio::sync::broadcast::error::RecvError;
    assert!(super::recv_woke(Ok(())));
    assert!(super::recv_woke::<()>(Err(RecvError::Lagged(4))));
    assert!(!super::recv_woke::<()>(Err(RecvError::Closed)));
}

struct BlockingLink {
    inner: Scripted,
    entered: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    release: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
}

impl super::EffectLink for BlockingLink {
    fn exchange(&self, request: String) -> Result<String, super::EffectLinkFault> {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let op = value["op"].as_str().unwrap();
        if op == "navigate" || op == "act" {
            if let Some(tx) = self.entered.lock().unwrap().take() {
                let _ = tx.send(());
            }
            let _ = self.release.lock().unwrap().recv();
        }
        self.inner.exchange(request)
    }
}

async fn assert_in_flight_feed_observes_active_tab(call: BrowserEffect) {
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let link = Arc::new(BlockingLink {
        inner: scripted(nessa_browser_contracts::AgentAccessMode::On, true, true),
        entered: std::sync::Mutex::new(Some(entered_tx)),
        release: std::sync::Mutex::new(release_rx),
    });
    let host = Arc::new(connect(ask_review(), link));
    let mut feed = host.feed();
    assert!(feed.active_tabs().is_empty());

    let expected_tab = call.tab.to_string();
    let in_flight = tokio::spawn({
        let host = Arc::clone(&host);
        async move { run(&host, call, allow(RulePrincipal::Owner)).await }
    });

    tokio::time::timeout(Duration::from_secs(5), entered_rx)
        .await
        .expect("effect entered bridge")
        .expect("entered channel open");
    let woke_active = tokio::time::timeout(Duration::from_secs(5), feed.changed())
        .await
        .expect("feed woke on active edge");
    assert!(woke_active);

    let (mut feed, active_from_feed) = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::spawn(async move {
            let tabs = feed.active_tabs();
            (feed, tabs)
        }),
    )
    .await
    .expect("feed.active_tabs() must not block on EffectSession mutex")
    .expect("active_tabs task joined");
    assert_eq!(active_from_feed, vec![expected_tab.clone()]);
    assert_eq!(host.active_tabs(), vec![expected_tab]);

    release_tx.send(()).unwrap();

    let woke_idle = tokio::time::timeout(Duration::from_secs(5), feed.changed())
        .await
        .expect("feed woke on idle edge");
    assert!(woke_idle);

    let outcome = tokio::time::timeout(Duration::from_secs(5), in_flight)
        .await
        .expect("effect finished")
        .expect("task joined")
        .expect("effect ok");
    assert_eq!(outcome["outcome"], "ok");
    assert!(feed.active_tabs().is_empty());
    assert!(host.active_tabs().is_empty());

    drop(host);
    let woke_reset = tokio::time::timeout(Duration::from_secs(5), feed.changed())
        .await
        .expect("feed woke on drop reset");
    assert!(woke_reset);
    let closed = tokio::time::timeout(Duration::from_secs(5), feed.changed())
        .await
        .expect("feed observed close");
    assert!(!closed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn feed_observes_active_tab_while_navigate_and_act_are_in_flight() {
    assert_in_flight_feed_observes_active_tab(effect("in-flight-nav", 1)).await;

    let mut act = effect("in-flight-act", 1);
    act.tool = BrowserTool::Act;
    act.url = None;
    act.batch = Some(
        nessa_browser_contracts::ActBatch::try_new(
            vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
            false,
        )
        .unwrap(),
    );
    assert_in_flight_feed_observes_active_tab(act).await;
}
