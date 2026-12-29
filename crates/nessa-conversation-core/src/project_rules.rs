//! Pure project-rule transitions, compare-and-set checks, rule-basis staleness, and rule-question gating.

use crate::channel_id::DEFAULT_CHANNEL_ID;

/// Maximum number of active/stored rules retained per project.
pub const MAX_PROJECT_RULES: usize = 64;

/// Most rules in force in one project: its own and the person's own for all projects.
pub const MAX_RULES_IN_FORCE: usize = 2 * MAX_PROJECT_RULES;

/// Where a person's rules for all projects are kept, named in place of a project identifier.
pub const ALL_PROJECTS: &str = "all";

/// Returns whether the rules kept under `project_id` belong to one person
/// rather than to everyone in a project (`O(1)`).
pub fn rules_are_personal(project_id: &str) -> bool {
    project_id == ALL_PROJECTS || project_id == DEFAULT_CHANNEL_ID
}

/// Maximum number of open proposals retained per project.
pub const MAX_RULE_PROPOSALS: usize = 64;

/// Maximum number of history rows retained per rule.
pub const MAX_RULE_HISTORY_PER_RULE: usize = 64;

/// Maximum UTF-8 byte length of one rule or proposal statement.
pub const MAX_RULE_TEXT_BYTES: usize = 240;

/// Maximum UTF-8 byte length of a rule source's label.
pub const MAX_RULE_SOURCE_LABEL_BYTES: usize = 128;

/// Maximum UTF-8 byte length of a rule identifier.
pub const MAX_RULE_ID_BYTES: usize = 64;

/// Maximum number of top guess topics returned by decision overview.
pub const MAX_OVERVIEW_GUESSES: usize = 20;

/// Lifecycle state of a project rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleState {
    /// Active rule injected into agent turns and valid for citations.
    Confirmed,
    /// Retired rule kept for history; no longer active or citable.
    Retired,
    /// Declined topic ("Ask me each time"); blocks future rule questions.
    Declined,
}

impl RuleState {
    /// Wire and storage representation of this rule state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Retired => "retired",
            Self::Declined => "declined",
        }
    }

    /// Parse a stored or wire rule state string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "confirmed" => Some(Self::Confirmed),
            "retired" => Some(Self::Retired),
            "declined" => Some(Self::Declined),
            _ => None,
        }
    }
}

/// Live validity of a cited rule revision relative to the project's current rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleBasisStatus {
    /// Cited rule is confirmed at the exact cited revision.
    Current,
    /// Cited rule is still confirmed, but at a newer revision.
    Changed,
    /// Cited rule is retired, declined, or missing.
    Retired,
}

/// Mutation kind applied to a project rule record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleMutationKind {
    /// Confirm a brand-new rule directly.
    ConfirmNew,
    /// Accept a proposal creating a new rule or updating an existing rule at `base_rev`.
    AcceptProposal,
    /// Edit an existing confirmed rule at `base_rev`.
    Edit,
    /// Retire an existing confirmed rule at `base_rev`.
    Retire,
    /// Mark a new or existing rule topic as declined ("Ask me each time").
    Decline,
}

/// Minimal snapshot of a stored project rule needed for pure basis and CAS checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSnapshot<Id> {
    /// Stable rule identifier.
    pub id: Id,
    /// Current lifecycle state.
    pub state: RuleState,
    /// Monotonic revision number (`>= 1`).
    pub rev: u64,
}

/// Rule revision citation carried on an ask assumption or proposal target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleBasisRef<Id> {
    /// Cited rule identifier.
    pub id: Id,
    /// Cited rule revision.
    pub rev: u64,
}

/// Resulting state and revision after a validated rule mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleTransition {
    /// State to commit.
    pub next_state: RuleState,
    /// Monotonic revision to commit.
    pub next_rev: u64,
}

/// Typed failure when validating a compare-and-set rule transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleWriteError {
    /// Target rule does not exist.
    NotFound,
    /// Supplied `base_rev` does not match the current revision.
    StaleRevision {
        /// Current stored revision (`0` when no rule exists yet).
        current_rev: u64,
    },
    /// Rule is already in a terminal state that refuses this transition.
    AlreadyTerminal,
    /// Incrementing the revision would overflow `u64`.
    RevisionOverflow,
}

/// Result of checking every rule citation on an ask against current project rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasisValidation<Id> {
    /// Every cited rule is currently confirmed at the exact cited revision.
    Valid,
    /// Cited rule is confirmed, but its revision no longer matches.
    Stale {
        /// Cited rule identifier.
        id: Id,
        /// Current confirmed revision.
        current_rev: u64,
    },
    /// Cited rule is missing, retired, or declined.
    NotConfirmed {
        /// Cited rule identifier.
        id: Id,
        /// Current state if the rule exists.
        state: Option<RuleState>,
        /// Current revision if the rule exists.
        current_rev: Option<u64>,
    },
}

/// Reason a rule question may not be opened for a settled decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleQuestionBlock {
    /// The person turned off rule questions for this scope.
    SettingOff,
    /// Another rule question is already open in this project.
    AlreadyOpen,
    /// The source decision did not rely on any guess assumption.
    NoGuessBasis,
    /// A rule question was already opened for this source decision.
    AlreadyAskedForDecision,
    /// The person previously declined this rule topic ("Ask me each time").
    TopicDeclined,
}

/// Validate a compare-and-set transition on a project rule (`O(1)` time and space).
pub const fn next_rule_transition(
    current: Option<(RuleState, u64)>,
    kind: RuleMutationKind,
    base_rev: Option<u64>,
) -> Result<RuleTransition, RuleWriteError> {
    match kind {
        RuleMutationKind::ConfirmNew => match current {
            None => match base_rev {
                None | Some(0) => Ok(RuleTransition {
                    next_state: RuleState::Confirmed,
                    next_rev: 1,
                }),
                Some(_) => Err(RuleWriteError::StaleRevision { current_rev: 0 }),
            },
            Some((_, current_rev)) => Err(RuleWriteError::StaleRevision { current_rev }),
        },
        RuleMutationKind::AcceptProposal => match current {
            None => match base_rev {
                None | Some(0) => Ok(RuleTransition {
                    next_state: RuleState::Confirmed,
                    next_rev: 1,
                }),
                Some(_) => Err(RuleWriteError::StaleRevision { current_rev: 0 }),
            },
            Some((RuleState::Retired | RuleState::Declined, _)) => {
                Err(RuleWriteError::AlreadyTerminal)
            }
            Some((RuleState::Confirmed, current_rev)) => match base_rev {
                Some(expected) if expected == current_rev => match current_rev.checked_add(1) {
                    Some(next_rev) => Ok(RuleTransition {
                        next_state: RuleState::Confirmed,
                        next_rev,
                    }),
                    None => Err(RuleWriteError::RevisionOverflow),
                },
                _ => Err(RuleWriteError::StaleRevision { current_rev }),
            },
        },
        RuleMutationKind::Edit => match current {
            None => Err(RuleWriteError::NotFound),
            Some((RuleState::Confirmed, current_rev)) => match base_rev {
                Some(expected) if expected == current_rev => match current_rev.checked_add(1) {
                    Some(next_rev) => Ok(RuleTransition {
                        next_state: RuleState::Confirmed,
                        next_rev,
                    }),
                    None => Err(RuleWriteError::RevisionOverflow),
                },
                _ => Err(RuleWriteError::StaleRevision { current_rev }),
            },
            Some((RuleState::Retired | RuleState::Declined, _)) => {
                Err(RuleWriteError::AlreadyTerminal)
            }
        },
        RuleMutationKind::Retire => match current {
            None => Err(RuleWriteError::NotFound),
            Some((RuleState::Confirmed, current_rev)) => match base_rev {
                Some(expected) if expected == current_rev => match current_rev.checked_add(1) {
                    Some(next_rev) => Ok(RuleTransition {
                        next_state: RuleState::Retired,
                        next_rev,
                    }),
                    None => Err(RuleWriteError::RevisionOverflow),
                },
                _ => Err(RuleWriteError::StaleRevision { current_rev }),
            },
            Some((RuleState::Retired | RuleState::Declined, _)) => {
                Err(RuleWriteError::AlreadyTerminal)
            }
        },
        RuleMutationKind::Decline => match current {
            None => match base_rev {
                None | Some(0) => Ok(RuleTransition {
                    next_state: RuleState::Declined,
                    next_rev: 1,
                }),
                Some(_) => Err(RuleWriteError::StaleRevision { current_rev: 0 }),
            },
            Some((RuleState::Declined, _)) => Err(RuleWriteError::AlreadyTerminal),
            Some((RuleState::Confirmed | RuleState::Retired, current_rev)) => match base_rev {
                Some(expected) if expected == current_rev => match current_rev.checked_add(1) {
                    Some(next_rev) => Ok(RuleTransition {
                        next_state: RuleState::Declined,
                        next_rev,
                    }),
                    None => Err(RuleWriteError::RevisionOverflow),
                },
                _ => Err(RuleWriteError::StaleRevision { current_rev }),
            },
        },
    }
}

/// Compute live basis status for one cited rule (`O(n)` time where `n <= MAX_RULES_IN_FORCE`, `O(1)` space).
#[must_use]
pub fn rule_basis_status<Id: PartialEq>(
    rules: &[RuleSnapshot<Id>],
    cited: &RuleBasisRef<Id>,
) -> RuleBasisStatus {
    let mut index = 0;
    while index < rules.len() {
        let rule = &rules[index];
        if rule.id == cited.id {
            return match rule.state {
                RuleState::Confirmed if rule.rev == cited.rev => RuleBasisStatus::Current,
                RuleState::Confirmed => RuleBasisStatus::Changed,
                RuleState::Retired | RuleState::Declined => RuleBasisStatus::Retired,
            };
        }
        index += 1;
    }
    RuleBasisStatus::Retired
}

/// Validate all rule citations on an ask (`O(m * n)` time where `m <= 4` and `n <= MAX_RULES_IN_FORCE`, `O(1)` space).
#[must_use]
pub fn validate_cited_bases<Id: Copy + PartialEq>(
    rules: &[RuleSnapshot<Id>],
    cited: &[RuleBasisRef<Id>],
) -> BasisValidation<Id> {
    let mut c = 0;
    while c < cited.len() {
        let target = &cited[c];
        let mut found: Option<&RuleSnapshot<Id>> = None;
        let mut r = 0;
        while r < rules.len() {
            if rules[r].id == target.id {
                found = Some(&rules[r]);
                break;
            }
            r += 1;
        }
        match found {
            None => {
                return BasisValidation::NotConfirmed {
                    id: target.id,
                    state: None,
                    current_rev: None,
                };
            }
            Some(rule) if rule.state != RuleState::Confirmed => {
                return BasisValidation::NotConfirmed {
                    id: target.id,
                    state: Some(rule.state),
                    current_rev: Some(rule.rev),
                };
            }
            Some(rule) if rule.rev != target.rev => {
                return BasisValidation::Stale {
                    id: target.id,
                    current_rev: rule.rev,
                };
            }
            Some(_) => {}
        }
        c += 1;
    }
    BasisValidation::Valid
}

/// Whether any cited rule basis is no longer confirmed at its cited revision (`O(m * n)` time, `O(1)` space).
#[must_use]
pub fn has_stale_rule_basis<Id: PartialEq>(
    rules: &[RuleSnapshot<Id>],
    cited: &[RuleBasisRef<Id>],
) -> bool {
    let mut c = 0;
    while c < cited.len() {
        if rule_basis_status(rules, &cited[c]) != RuleBasisStatus::Current {
            return true;
        }
        c += 1;
    }
    false
}

/// Whether a proposal targeting `target_rule` is stale against current rules (`O(n)` time, `O(1)` space).
#[must_use]
pub fn proposal_is_stale<Id: PartialEq>(
    rules: &[RuleSnapshot<Id>],
    target_rule: Option<&RuleBasisRef<Id>>,
) -> bool {
    match target_rule {
        None => false,
        Some(target) => rule_basis_status(rules, target) != RuleBasisStatus::Current,
    }
}

/// Check all five invariants gating opening a rule question (`O(1)` time and space).
pub const fn can_open_rule_question(
    setting_enabled: bool,
    open_questions_in_project: usize,
    settled_had_guess: bool,
    already_asked_for_decision: bool,
    topic_state: Option<RuleState>,
) -> Result<(), RuleQuestionBlock> {
    if !setting_enabled {
        return Err(RuleQuestionBlock::SettingOff);
    }
    if open_questions_in_project > 0 {
        return Err(RuleQuestionBlock::AlreadyOpen);
    }
    if !settled_had_guess {
        return Err(RuleQuestionBlock::NoGuessBasis);
    }
    if already_asked_for_decision {
        return Err(RuleQuestionBlock::AlreadyAskedForDecision);
    }
    if matches!(topic_state, Some(RuleState::Declined)) {
        return Err(RuleQuestionBlock::TopicDeclined);
    }
    Ok(())
}

/// Validate a rule-question target and capture its base revision (`O(n)` time where `n <= MAX_RULES_IN_FORCE`, `O(1)` space).
pub fn resolve_rule_question_target<Id: PartialEq>(
    rules: &[RuleSnapshot<Id>],
    target_id: Option<&Id>,
    requested_base_rev: Option<u64>,
) -> Result<Option<u64>, RuleWriteError> {
    let Some(target_id) = target_id else {
        return match requested_base_rev {
            None | Some(0) => Ok(None),
            Some(_) => Err(RuleWriteError::StaleRevision { current_rev: 0 }),
        };
    };
    let mut index = 0;
    while index < rules.len() {
        let rule = &rules[index];
        if rule.id == *target_id {
            if rule.state == RuleState::Declined {
                return Err(RuleWriteError::AlreadyTerminal);
            }
            if let Some(expected) = requested_base_rev {
                if expected != rule.rev {
                    return Err(RuleWriteError::StaleRevision {
                        current_rev: rule.rev,
                    });
                }
            }
            return Ok(Some(rule.rev));
        }
        index += 1;
    }
    Err(RuleWriteError::NotFound)
}

/// Normalize rule text into a canonical topic key (`O(n)` time and space).
#[must_use]
pub fn normalize_topic_key(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rules_outside_a_project_are_personal() {
        assert!(rules_are_personal(ALL_PROJECTS));
        assert!(rules_are_personal(DEFAULT_CHANNEL_ID));
        assert!(!rules_are_personal("ch_abcdefghij"));
        assert!(!crate::channel_id::is_valid_channel_id(ALL_PROJECTS));
    }

    #[test]
    fn confirm_edit_retire_and_stale_cas_transitions() {
        assert_eq!(
            next_rule_transition(None, RuleMutationKind::ConfirmNew, None),
            Ok(RuleTransition {
                next_state: RuleState::Confirmed,
                next_rev: 1,
            })
        );
        assert_eq!(
            next_rule_transition(None, RuleMutationKind::ConfirmNew, Some(2)),
            Err(RuleWriteError::StaleRevision { current_rev: 0 })
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Confirmed, 1)),
                RuleMutationKind::Edit,
                Some(1)
            ),
            Ok(RuleTransition {
                next_state: RuleState::Confirmed,
                next_rev: 2,
            })
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Confirmed, 2)),
                RuleMutationKind::Edit,
                Some(1)
            ),
            Err(RuleWriteError::StaleRevision { current_rev: 2 })
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Confirmed, 2)),
                RuleMutationKind::Retire,
                Some(2)
            ),
            Ok(RuleTransition {
                next_state: RuleState::Retired,
                next_rev: 3,
            })
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Retired, 3)),
                RuleMutationKind::Edit,
                Some(3)
            ),
            Err(RuleWriteError::AlreadyTerminal)
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Retired, 3)),
                RuleMutationKind::AcceptProposal,
                Some(3)
            ),
            Err(RuleWriteError::AlreadyTerminal)
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Declined, 1)),
                RuleMutationKind::AcceptProposal,
                Some(1)
            ),
            Err(RuleWriteError::AlreadyTerminal)
        );
        assert_eq!(
            next_rule_transition(
                Some((RuleState::Confirmed, u64::MAX)),
                RuleMutationKind::Edit,
                Some(u64::MAX)
            ),
            Err(RuleWriteError::RevisionOverflow)
        );
    }

    #[test]
    fn basis_validation_and_staleness_agree() {
        let rules = [
            RuleSnapshot {
                id: 1u8,
                state: RuleState::Confirmed,
                rev: 2,
            },
            RuleSnapshot {
                id: 2u8,
                state: RuleState::Retired,
                rev: 3,
            },
        ];
        assert_eq!(
            rule_basis_status(&rules, &RuleBasisRef { id: 1, rev: 2 }),
            RuleBasisStatus::Current
        );
        assert_eq!(
            rule_basis_status(&rules, &RuleBasisRef { id: 1, rev: 1 }),
            RuleBasisStatus::Changed
        );
        assert_eq!(
            rule_basis_status(&rules, &RuleBasisRef { id: 2, rev: 3 }),
            RuleBasisStatus::Retired
        );
        assert_eq!(
            rule_basis_status(&rules, &RuleBasisRef { id: 9, rev: 1 }),
            RuleBasisStatus::Retired
        );
        assert_eq!(
            validate_cited_bases(&rules, &[RuleBasisRef { id: 1, rev: 2 }]),
            BasisValidation::Valid
        );
        assert!(!has_stale_rule_basis(
            &rules,
            &[RuleBasisRef { id: 1, rev: 2 }]
        ));
        assert_eq!(
            validate_cited_bases(&rules, &[RuleBasisRef { id: 1, rev: 1 }]),
            BasisValidation::Stale {
                id: 1,
                current_rev: 2,
            }
        );
        assert!(has_stale_rule_basis(
            &rules,
            &[RuleBasisRef { id: 1, rev: 1 }]
        ));
        assert_eq!(
            validate_cited_bases(&rules, &[RuleBasisRef { id: 2, rev: 3 }]),
            BasisValidation::NotConfirmed {
                id: 2,
                state: Some(RuleState::Retired),
                current_rev: Some(3),
            }
        );
        assert!(proposal_is_stale(
            &rules,
            Some(&RuleBasisRef { id: 1, rev: 1 })
        ));
        assert!(!proposal_is_stale(
            &rules,
            Some(&RuleBasisRef { id: 1, rev: 2 })
        ));
        assert!(!proposal_is_stale(&rules, None));
    }

    #[test]
    fn rule_question_guards_cover_every_block() {
        assert_eq!(can_open_rule_question(true, 0, true, false, None), Ok(()));
        assert_eq!(
            can_open_rule_question(false, 0, true, false, None),
            Err(RuleQuestionBlock::SettingOff)
        );
        assert_eq!(
            can_open_rule_question(true, 1, true, false, None),
            Err(RuleQuestionBlock::AlreadyOpen)
        );
        assert_eq!(
            can_open_rule_question(true, 0, false, false, None),
            Err(RuleQuestionBlock::NoGuessBasis)
        );
        assert_eq!(
            can_open_rule_question(true, 0, true, true, None),
            Err(RuleQuestionBlock::AlreadyAskedForDecision)
        );
        assert_eq!(
            can_open_rule_question(true, 0, true, false, Some(RuleState::Declined)),
            Err(RuleQuestionBlock::TopicDeclined)
        );
    }

    #[test]
    fn rule_question_target_resolution_captures_and_guards_rev() {
        let rules = [
            RuleSnapshot {
                id: 1u8,
                state: RuleState::Confirmed,
                rev: 3,
            },
            RuleSnapshot {
                id: 2u8,
                state: RuleState::Declined,
                rev: 2,
            },
        ];
        assert_eq!(resolve_rule_question_target(&rules, None, None), Ok(None));
        assert_eq!(
            resolve_rule_question_target(&rules, None, Some(0)),
            Ok(None)
        );
        assert_eq!(
            resolve_rule_question_target(&rules, None, Some(1)),
            Err(RuleWriteError::StaleRevision { current_rev: 0 })
        );
        assert_eq!(
            resolve_rule_question_target(&rules, Some(&1), None),
            Ok(Some(3))
        );
        assert_eq!(
            resolve_rule_question_target(&rules, Some(&1), Some(3)),
            Ok(Some(3))
        );
        assert_eq!(
            resolve_rule_question_target(&rules, Some(&1), Some(2)),
            Err(RuleWriteError::StaleRevision { current_rev: 3 })
        );
        assert_eq!(
            resolve_rule_question_target(&rules, Some(&2), None),
            Err(RuleWriteError::AlreadyTerminal)
        );
        assert_eq!(
            resolve_rule_question_target(&rules, Some(&9), None),
            Err(RuleWriteError::NotFound)
        );
    }

    #[test]
    fn topic_key_normalization_folds_case_collapses_whitespace_and_is_idempotent() {
        assert_eq!(normalize_topic_key(""), "");
        assert_eq!(normalize_topic_key("   \t\r\n  "), "");
        assert_eq!(
            normalize_topic_key("  Keep   Money\tEvents\nIn ORDER!  "),
            "keep money events in order!"
        );
        assert_eq!(
            normalize_topic_key("  ÜBER   Strasse—v2  "),
            "über strasse—v2"
        );
        for sample in [
            "",
            "   ",
            "Keep order.",
            "  Keep   ORDER\t\n(v2)!  ",
            "ÜBER   Strasse",
        ] {
            let once = normalize_topic_key(sample);
            let twice = normalize_topic_key(&once);
            assert_eq!(once, twice);
        }
    }
}
