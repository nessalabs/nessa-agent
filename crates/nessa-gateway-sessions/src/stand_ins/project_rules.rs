use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::{
    ConversationCaller, ProjectRuleProposalView, ProjectRulesRead, RuleChangeOp, RuleChangeOutcome,
    RuleChangeRequest, StoredProjectRule, StoredProjectRuleHistoryEntry, StoredProjectRuleProposal,
    StoredRuleSource,
};
use nessa_conversation_core::project_rules::{
    next_rule_transition, RuleMutationKind, RuleState, RuleTransition, RuleWriteError,
};
use nessa_product_values::Applied;
use nessa_protocol::product_contract::generated::ConversationErrorCode as Code;

use super::decision_book::BookFault;
use crate::failed::Failed;
use crate::project_rules::{RulesAsked, RulesOfProjects};

type Person = (String, String);

#[derive(Debug, Default)]
struct Kept {
    rules: Vec<(Person, StoredProjectRule)>,
    proposals: Vec<(Person, StoredProjectRuleProposal)>,
    guesses: Vec<(Person, String)>,
    fault: Option<BookFault>,
    made: u64,
    changed_by: Vec<ConversationCaller>,
}

#[derive(Debug, Default)]
pub struct KeptProjectRules(Mutex<Kept>);

const LOST: Failed = Failed {
    code: Code::TemporarilyUnavailable,
    applied: Applied::Unknown,
};

const fn refused(code: Code) -> Failed {
    Failed {
        code,
        applied: Applied::No,
    }
}

const INVALID: Failed = refused(Code::InvalidRequest);

fn person(by: &ConversationCaller) -> Person {
    (
        by.organization_id.as_str().to_owned(),
        by.answerer().as_str().to_owned(),
    )
}

fn next(
    current: Option<(RuleState, u64)>,
    kind: RuleMutationKind,
    base: Option<u64>,
) -> Result<RuleTransition, Failed> {
    next_rule_transition(current, kind, base).map_err(|error| {
        refused(match error {
            RuleWriteError::NotFound => Code::RuleNotFound,
            RuleWriteError::RevisionOverflow => Code::RuleLimitReached,
            RuleWriteError::StaleRevision { .. } | RuleWriteError::AlreadyTerminal => {
                Code::RuleStale
            }
        })
    })
}

impl Kept {
    fn id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("{kind}_{}", self.made)
    }

    fn write(
        &mut self,
        by: &ConversationCaller,
        change: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed> {
        let mut outcome = RuleChangeOutcome {
            project_id: change.project_id.clone(),
            rule: None,
            proposal: None,
            ask_id: None,
        };
        let said = change.text.as_deref().map(str::trim);
        let said = said.filter(|text| !text.is_empty()).map(str::to_owned);
        let blank = change.text.is_some() && said.is_none();
        if blank && matches!(change.op, RuleChangeOp::Confirm | RuleChangeOp::Decline) {
            return Err(INVALID);
        }
        let mut told = |kind, base, text: Option<String>, target: Option<String>| {
            self.move_rule(by, &change, kind, base, text, target)
        };
        match change.op {
            RuleChangeOp::Confirm if change.proposal_id.is_none() => {
                let text = said.ok_or(INVALID)?;
                let kind = RuleMutationKind::ConfirmNew;
                outcome.rule = Some(told(kind, change.base_rev, Some(text), None)?);
            }
            RuleChangeOp::Edit => {
                let text = said.ok_or(INVALID)?;
                let rule = change.rule_id.clone().ok_or(INVALID)?;
                let base = Some(change.base_rev.ok_or(INVALID)?);
                outcome.rule = Some(told(RuleMutationKind::Edit, base, Some(text), Some(rule))?);
            }
            RuleChangeOp::Retire => {
                let rule = change.rule_id.clone().ok_or(INVALID)?;
                let base = Some(change.base_rev.ok_or(INVALID)?);
                outcome.rule = Some(told(RuleMutationKind::Retire, base, None, Some(rule))?);
            }
            RuleChangeOp::Decline => {
                let kind = RuleMutationKind::Decline;
                outcome.rule = Some(told(kind, change.base_rev, said, change.rule_id.clone())?);
            }
            RuleChangeOp::Propose => {
                let said = said.ok_or(INVALID)?;
                match (&change.rule_id, change.base_rev) {
                    (None, None | Some(0)) => {}
                    (Some(rule), Some(base)) if base > 0 => self.current(by, rule, base)?,
                    _ => return Err(INVALID),
                }
                let proposal = StoredProjectRuleProposal {
                    id: self.id("proposal"),
                    project_id: change.project_id,
                    rule_id: change.rule_id,
                    base_rev: change.base_rev.unwrap_or(0),
                    proposed_text: said,
                    proposer: by.answerer().as_str().to_owned(),
                    source: change.source.unwrap_or_else(by_hand),
                    state: "open".to_owned(),
                    created_at_ms: 1,
                    resolved_by: None,
                    resolved_at_ms: None,
                };
                self.proposals.push((person(by), proposal.clone()));
                outcome.proposal = Some(fresh(proposal));
            }
            RuleChangeOp::Confirm | RuleChangeOp::Reject => {
                let id = change.proposal_id.clone().ok_or(INVALID)?;
                let mine = person(by);
                let place = self
                    .proposals
                    .iter()
                    .position(|(owner, open)| owner == &mine && open.id == id)
                    .ok_or(refused(Code::RuleNotFound))?;
                let (_, mut proposal) = self.proposals[place].clone();
                let moved = change
                    .base_rev
                    .is_some_and(|base| base != proposal.base_rev);
                if change.op == RuleChangeOp::Confirm && moved {
                    return Err(refused(Code::RuleStale));
                }
                if change.op == RuleChangeOp::Confirm {
                    let change = RuleChangeRequest {
                        source: Some(proposal.source.clone()),
                        ..change
                    };
                    outcome.rule = Some(self.move_rule(
                        by,
                        &change,
                        RuleMutationKind::AcceptProposal,
                        Some(proposal.base_rev),
                        said.or_else(|| Some(proposal.proposed_text.clone())),
                        proposal.rule_id.clone(),
                    )?);
                    proposal.state = "accepted".to_owned();
                } else {
                    proposal.state = "rejected".to_owned();
                }
                self.proposals.remove(place);
                outcome.proposal = Some(fresh(proposal));
            }
            RuleChangeOp::AskQuestion => {
                said.ok_or(INVALID)?;
                let source = change.source.and_then(|source| source.ask_id);
                let guess = (person(by), source.ok_or(INVALID)?);
                let place = self.guesses.iter().position(|kept| kept == &guess);
                self.guesses
                    .remove(place.ok_or(refused(Code::RuleQuestionNotAllowed))?);
                outcome.ask_id = Some(uuid::Uuid::new_v4().simple().to_string());
            }
        }
        Ok(outcome)
    }

    fn current(&self, by: &ConversationCaller, rule: &str, base: u64) -> Result<(), Failed> {
        let mine = person(by);
        let mut rules = self.rules.iter();
        let kept = rules.find(|(owner, kept)| owner == &mine && kept.id == rule);
        let (_, kept) = kept.ok_or(refused(Code::RuleNotFound))?;
        if kept.state == RuleState::Confirmed && kept.rev == base {
            Ok(())
        } else {
            Err(refused(Code::RuleStale))
        }
    }

    fn move_rule(
        &mut self,
        by: &ConversationCaller,
        change: &RuleChangeRequest,
        kind: RuleMutationKind,
        base: Option<u64>,
        text: Option<String>,
        target: Option<String>,
    ) -> Result<StoredProjectRule, Failed> {
        let mine = person(by);
        let place = target.as_ref().map(|id| {
            self.rules
                .iter()
                .position(|(owner, rule)| owner == &mine && &rule.id == id)
        });
        let place = match place {
            Some(None) => return Err(refused(Code::RuleNotFound)),
            Some(found) => found,
            None => None,
        };
        let current = place.map(|at| &self.rules[at].1);
        let moved = next(current.map(|rule| (rule.state, rule.rev)), kind, base)?;
        let text = text
            .or_else(|| current.map(|rule| rule.text.clone()))
            .ok_or(INVALID)?;
        let action = match moved.next_state {
            RuleState::Retired => "retire",
            RuleState::Declined => "decline",
            RuleState::Confirmed if place.is_none() => "confirm",
            RuleState::Confirmed => "edit",
        };
        let written_by = by.answerer().as_str().to_owned();
        let entry = StoredProjectRuleHistoryEntry {
            rev: moved.next_rev,
            action: action.to_owned(),
            actor_id: written_by.clone(),
            text: text.clone(),
            at_ms: 1,
        };
        let at = match place {
            Some(at) => at,
            None => {
                let rule = StoredProjectRule {
                    id: self.id("rule"),
                    project_id: change.project_id.clone(),
                    text: text.clone(),
                    state: moved.next_state,
                    rev: 0,
                    source: change.source.clone().unwrap_or_else(by_hand),
                    topic_key: None,
                    created_by: written_by.clone(),
                    created_at_ms: 1,
                    updated_by: written_by.clone(),
                    updated_at_ms: 1,
                    history: Vec::new(),
                };
                self.rules.push((mine, rule));
                self.rules.len() - 1
            }
        };
        let rule = &mut self.rules[at].1;
        rule.text = text;
        rule.state = moved.next_state;
        rule.rev = moved.next_rev;
        rule.updated_by = written_by;
        rule.history.push(entry);
        Ok(rule.clone())
    }
}

fn by_hand() -> StoredRuleSource {
    StoredRuleSource {
        kind: "manual".to_owned(),
        label: "Project rule".to_owned(),
        ask_id: None,
        assumption: None,
        vision_url: None,
        content_hash: None,
    }
}

fn fresh(proposal: StoredProjectRuleProposal) -> ProjectRuleProposalView {
    ProjectRuleProposalView {
        proposal,
        stale: false,
    }
}

impl KeptProjectRules {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put_guess(&self, by: &ConversationCaller, ask: &str) {
        self.kept().guesses.push((person(by), ask.to_owned()));
    }

    pub fn next(&self, fault: BookFault) {
        self.kept().fault = Some(fault);
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        self.kept().changed_by.clone()
    }
}

#[async_trait]
impl RulesOfProjects for KeptProjectRules {
    async fn read(
        &self,
        by: ConversationCaller,
        asked: RulesAsked,
    ) -> Result<ProjectRulesRead, Failed> {
        let mut kept = self.kept();
        if kept.fault.take().is_some() {
            return Err(refused(Code::TemporarilyUnavailable));
        }
        if asked.project != "default" {
            return Err(refused(Code::ChannelNotFound));
        }
        let mine = person(&by);
        let wanted = |id: Option<&String>| asked.rule.is_none() || asked.rule.as_ref() == id;
        let theirs = kept.rules.iter().filter(|(owner, _)| owner == &mine);
        let rules: Vec<StoredProjectRule> = theirs.map(|(_, rule)| rule.clone()).collect();
        let open = kept.proposals.iter().filter(|(owner, _)| owner == &mine);
        Ok(ProjectRulesRead {
            project_id: asked.project.clone(),
            proposals: open
                .map(|(_, proposal)| proposal)
                .filter(|proposal| wanted(proposal.rule_id.as_ref()))
                .map(|proposal| ProjectRuleProposalView {
                    stale: proposal.rule_id.as_ref().is_some_and(|id| {
                        !rules.iter().any(|rule| {
                            &rule.id == id
                                && rule.rev == proposal.base_rev
                                && rule.state == RuleState::Confirmed
                        })
                    }),
                    proposal: proposal.clone(),
                })
                .collect(),
            rules: rules
                .iter()
                .filter(|rule| asked.inactive_too || rule.state == RuleState::Confirmed)
                .filter(|rule| wanted(Some(&rule.id)))
                .cloned()
                .map(|mut rule| {
                    if !asked.with_history {
                        rule.history.clear();
                    }
                    rule
                })
                .collect(),
        })
    }

    async fn change(
        &self,
        by: ConversationCaller,
        change: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed> {
        let mut kept = self.kept();
        let fault = kept.fault.take();
        if fault == Some(BookFault::Breaks) {
            return Err(LOST);
        }
        if change.project_id != "default" {
            return Err(refused(Code::ChannelNotFound));
        }
        let changed = kept.write(&by, change)?;
        kept.changed_by.push(by);
        match fault {
            Some(_) => Err(LOST),
            None => Ok(changed),
        }
    }
}
