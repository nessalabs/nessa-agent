use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, ProjectRulesRead, RuleChangeOp, RuleChangeOutcome, RuleChangeRequest,
    StoredRuleSource,
};
use nessa_conversation_core::project_rules::RuleState;
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;

use nessa_session_view::view::{AskAssumption, AssumptionBasis, OwnerAsk};

use super::an_ask;
use crate::failed::Failed;
use crate::project_rules::{RulesAsked, RulesOfProjects};

#[async_trait]
pub trait ProjectRulesHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn rules(&self) -> &dyn RulesOfProjects;

    async fn put_settled(&self, owner: &ConversationCaller, ask: OwnerAsk);
}

const fn refused(code: Code) -> Failed {
    Failed {
        code,
        applied: Applied::No,
    }
}

pub fn rule_change(op: RuleChangeOp) -> RuleChangeRequest {
    RuleChangeRequest {
        project_id: "default".to_owned(),
        op,
        rule_id: None,
        proposal_id: None,
        base_rev: None,
        text: None,
        source: None,
    }
}

fn saying(op: RuleChangeOp, text: &str) -> RuleChangeRequest {
    RuleChangeRequest {
        text: Some(text.to_owned()),
        ..rule_change(op)
    }
}

fn of(op: RuleChangeOp, rule: &str, base_rev: u64, text: Option<&str>) -> RuleChangeRequest {
    RuleChangeRequest {
        rule_id: Some(rule.to_owned()),
        base_rev: Some(base_rev),
        text: text.map(str::to_owned),
        ..rule_change(op)
    }
}

fn answering(op: RuleChangeOp, proposal: &str) -> RuleChangeRequest {
    RuleChangeRequest {
        proposal_id: Some(proposal.to_owned()),
        ..rule_change(op)
    }
}

pub async fn project_rules_contract(harness: &dyn ProjectRulesHarness) {
    a_rule_is_kept_edited_and_retired(harness).await;
    a_proposal_is_answered_once(harness).await;
    a_proposal_about_an_older_rule_is_told_as_stale(harness).await;
    a_topic_can_be_declined(harness).await;
    a_change_that_cannot_be_is_refused(harness).await;
    a_question_is_asked_once_about_a_guess(harness).await;
}

struct By<'a> {
    harness: &'a dyn ProjectRulesHarness,
    who: ConversationCaller,
}

impl By<'_> {
    async fn change(&self, change: RuleChangeRequest) -> Result<RuleChangeOutcome, Failed> {
        self.harness.rules().change(self.who.clone(), change).await
    }

    async fn read(&self, asked: RulesAsked) -> ProjectRulesRead {
        let asked = RulesAsked {
            project: "default".to_owned(),
            ..asked
        };
        let read = self.harness.rules().read(self.who.clone(), asked).await;
        read.expect("reads")
    }
}

fn by<'a>(harness: &'a dyn ProjectRulesHarness, who: &str) -> By<'a> {
    By {
        harness,
        who: harness.person(who, "rule"),
    }
}

async fn a_rule_is_kept_edited_and_retired(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "keeper");
    let kept = owner.change(saying(RuleChangeOp::Confirm, "Keep order"));
    let kept = kept.await.expect("keeps");
    assert_eq!((kept.project_id.as_str(), kept.ask_id), ("default", None));
    let rule = kept.rule.expect("a rule");
    assert_eq!((rule.state, rule.rev), (RuleState::Confirmed, 1));

    let edited = owner.change(of(RuleChangeOp::Edit, &rule.id, 1, Some("Keep all order")));
    let edited = edited.await.expect("edits").rule.expect("a rule");
    assert_eq!((edited.text.as_str(), edited.rev), ("Keep all order", 2));
    for op in [RuleChangeOp::Edit, RuleChangeOp::Retire] {
        let stale = owner.change(of(op, &rule.id, 1, Some("Other"))).await;
        assert_eq!(stale, Err(refused(Code::RuleStale)));
    }

    let read = owner.read(RulesAsked::default()).await;
    assert_eq!(read.rules.len(), 1);
    assert_eq!(read.rules[0].text, "Keep all order");
    assert!(read.rules[0].history.is_empty());
    let stranger = by(harness, "passer").read(RulesAsked::default()).await;
    assert!(stranger.rules.is_empty());

    let retired = owner.change(of(RuleChangeOp::Retire, &rule.id, 2, None));
    let retired = retired.await.expect("retires").rule.expect("a rule");
    assert_eq!((retired.state, retired.rev), (RuleState::Retired, 3));
    assert!(owner.read(RulesAsked::default()).await.rules.is_empty());
    let whole = RulesAsked {
        rule: Some(rule.id.clone()),
        inactive_too: true,
        with_history: true,
        ..RulesAsked::default()
    };
    let read = owner.read(whole).await.rules;
    let actions: Vec<_> = read[0]
        .history
        .iter()
        .map(|entry| (entry.rev, entry.action.as_str()))
        .collect();
    assert_eq!(actions, [(1, "confirm"), (2, "edit"), (3, "retire")]);
}

async fn a_proposal_is_answered_once(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "proposer");
    for (answer, state, rules) in [
        (RuleChangeOp::Reject, "rejected", 0),
        (RuleChangeOp::Confirm, "accepted", 1),
    ] {
        let source = StoredRuleSource {
            kind: "manual".to_owned(),
            label: "Said in a meeting".to_owned(),
            ask_id: None,
            assumption: None,
            vision_url: None,
            content_hash: None,
        };
        let made = owner.change(RuleChangeRequest {
            source: Some(source.clone()),
            ..saying(RuleChangeOp::Propose, "Ask before a delete")
        });
        let made = made.await.expect("proposes").proposal.expect("a proposal");
        assert!(!made.stale);
        assert_eq!(made.proposal.state, "open");
        let open = owner.read(RulesAsked::default()).await.proposals;
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].proposal.id, made.proposal.id);

        let blank = RuleChangeRequest {
            text: Some(" ".to_owned()),
            ..answering(RuleChangeOp::Confirm, &made.proposal.id)
        };
        assert_eq!(
            owner.change(blank).await,
            Err(refused(Code::InvalidRequest))
        );
        let told = owner.change(answering(answer, &made.proposal.id)).await;
        let told = told.expect("answers");
        if let Some(rule) = &told.rule {
            assert_eq!(rule.source, source);
        }
        let answered = told.proposal.map(|view| view.proposal.state);
        assert_eq!(answered.as_deref(), Some(state));
        assert_eq!(told.rule.is_some(), rules == 1);
        let read = owner.read(RulesAsked::default()).await;
        assert_eq!((read.rules.len(), read.proposals.len()), (rules, 0));
        let again = owner.change(answering(answer, &made.proposal.id)).await;
        let again = again.expect_err("refuses");
        assert_eq!(again.applied, Applied::No);
    }
}

async fn a_proposal_about_an_older_rule_is_told_as_stale(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "mover");
    let kept = owner.change(saying(RuleChangeOp::Confirm, "Two reviewers"));
    let rule = kept.await.expect("keeps").rule.expect("a rule");
    let about = of(RuleChangeOp::Propose, &rule.id, 1, Some("One reviewer"));
    let made = owner.change(about).await.expect("proposes").proposal;
    let made = made.expect("a proposal").proposal;
    let moved = owner.change(of(RuleChangeOp::Edit, &rule.id, 1, Some("Three")));
    moved.await.expect("edits");
    let read = owner.read(RulesAsked::default()).await.proposals;
    assert_eq!((read.len(), read[0].stale), (1, true));
    for (base, code) in [
        (Some(1), Code::RuleStale),
        (Some(0), Code::InvalidRequest),
        (None, Code::InvalidRequest),
    ] {
        let late = RuleChangeRequest {
            base_rev: base,
            ..of(RuleChangeOp::Propose, &rule.id, 1, Some("One reviewer"))
        };
        assert_eq!(owner.change(late).await, Err(refused(code)));
    }
    let late = owner.change(answering(RuleChangeOp::Confirm, &made.id));
    assert_eq!(late.await, Err(refused(Code::RuleStale)));
    let read = owner.read(RulesAsked::default()).await.rules;
    assert_eq!((read[0].text.as_str(), read[0].rev), ("Three", 2));

    let about = of(RuleChangeOp::Propose, &rule.id, 2, Some("Four"));
    let made = owner.change(about).await.expect("proposes").proposal;
    let made = made.expect("a proposal").proposal;
    let confirm = |base| RuleChangeRequest {
        base_rev: Some(base),
        ..answering(RuleChangeOp::Confirm, &made.id)
    };
    let other = owner.change(confirm(1)).await;
    assert_eq!(other, Err(refused(Code::RuleStale)));
    let kept = owner.change(confirm(2)).await.expect("accepts").rule;
    assert_eq!(kept.map(|rule| rule.rev), Some(3));
}

async fn a_topic_can_be_declined(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "decliner");
    let declined = owner.change(saying(RuleChangeOp::Decline, "Colour of buttons"));
    let rule = declined.await.expect("declines").rule.expect("a rule");
    assert_eq!((rule.state, rule.rev), (RuleState::Declined, 1));
    assert!(owner.read(RulesAsked::default()).await.rules.is_empty());
}

async fn a_change_that_cannot_be_is_refused(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "wrong");
    let invalid = Code::InvalidRequest;
    let nowhere = RuleChangeRequest {
        project_id: "ch_aaaaaaaaaa".to_owned(),
        ..saying(RuleChangeOp::Confirm, "Any")
    };
    for (change, code) in [
        (rule_change(RuleChangeOp::Confirm), invalid),
        (saying(RuleChangeOp::Confirm, "  "), invalid),
        (saying(RuleChangeOp::Edit, "No rule named"), invalid),
        (rule_change(RuleChangeOp::Retire), invalid),
        (saying(RuleChangeOp::Decline, " "), invalid),
        (rule_change(RuleChangeOp::Reject), invalid),
        (
            of(RuleChangeOp::Edit, "rule_none", 1, Some("Any")),
            Code::RuleNotFound,
        ),
        (
            of(RuleChangeOp::Propose, "rule_none", 1, Some("Any")),
            Code::RuleNotFound,
        ),
        (
            answering(RuleChangeOp::Reject, "proposal_none"),
            Code::RuleNotFound,
        ),
        (nowhere, Code::ChannelNotFound),
    ] {
        let told = owner.change(change.clone()).await;
        assert_eq!(told, Err(refused(code)), "{change:?}");
    }
    let nowhere = RulesAsked {
        project: "ch_aaaaaaaaaa".to_owned(),
        ..RulesAsked::default()
    };
    let read = harness.rules().read(owner.who.clone(), nowhere).await;
    assert_eq!(read, Err(refused(Code::ChannelNotFound)));
    assert!(owner.read(RulesAsked::default()).await.rules.is_empty());
}

async fn a_question_is_asked_once_about_a_guess(harness: &dyn ProjectRulesHarness) {
    let owner = by(harness, "asker");
    let guessed = OwnerAsk {
        assumptions: vec![AskAssumption {
            text: "Order matters".to_owned(),
            basis: AssumptionBasis::Guess,
        }],
        ..an_ask(&owner.who, '1', true)
    };
    let source = guessed.ask_id.clone();
    harness.put_settled(&owner.who, guessed).await;
    let about = |ask: Option<&str>| RuleChangeRequest {
        source: Some(StoredRuleSource {
            kind: "rule_question".to_owned(),
            label: "Rule question".to_owned(),
            ask_id: ask.map(str::to_owned),
            assumption: None,
            vision_url: None,
            content_hash: None,
        }),
        ..saying(RuleChangeOp::AskQuestion, "Always keep the order")
    };
    let not_allowed = Err(refused(Code::RuleQuestionNotAllowed));
    let nothing = owner.change(about(None)).await;
    assert_eq!(nothing, Err(refused(Code::InvalidRequest)));
    let unknown = "e".repeat(32);
    assert_eq!(owner.change(about(Some(&unknown))).await, not_allowed);
    let asked = owner.change(about(Some(&source))).await.expect("asks");
    assert!(asked.ask_id.is_some_and(|id| id != source));
    assert!(asked.rule.is_none() && asked.proposal.is_none());
    assert_eq!(owner.change(about(Some(&source))).await, not_allowed);
}
