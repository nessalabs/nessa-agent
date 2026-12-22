//! Pure Phase 5 decision-helper screening, deadline, dispatch, and agreement logic.

use crate::decision_voice_lease::auto_pick_due_ms;

/// Screening timeout in milliseconds before the gateway clock surfaces an ask (20 seconds).
pub const SCREENING_TIMEOUT_MS: u64 = 20_000;

/// Maximum helper notes kept per person and project.
pub const MAX_HELPER_NOTES: usize = 64;

/// Maximum UTF-8 byte length of a stored helper note.
pub const MAX_HELPER_NOTE_BYTES: usize = 240;

/// Maximum UTF-8 byte length of what a helper note says it was learned from.
pub const MAX_HELPER_NOTE_SOURCE_BYTES: usize = 128;

/// Maximum UTF-8 byte length of a helper return reason or screening note.
pub const MAX_SCREENING_REASON_BYTES: usize = 240;

/// Maximum UTF-8 byte length of a helper one-line "why you" summary.
pub const MAX_WHY_YOU_BYTES: usize = 160;

/// Maximum UTF-8 byte length of one kept change to a decision.
pub const MAX_DECISION_CHANGE_BYTES: usize = 240;

/// Newest changes kept on one decision.
pub const MAX_DECISION_CHANGES: usize = 16;

/// How long an ask the helper answered stays in its list (7 days).
pub const ANSWERED_LISTED_MS: u64 = 604_800_000;

/// How long an undelivered learn or reason turn is retried before it is closed (24 hours).
pub const HELPER_TURN_RETRY_WINDOW_MS: u64 = 86_400_000;

/// Classification of an open ask for screening eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskScreeningKind {
    /// Normal agent decision ask eligible for helper screening.
    Decision,
    /// Access request ask that bypasses screening.
    Access,
    /// Rule question ask that bypasses screening.
    RuleQuestion,
}

/// Current screening phase of an ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreeningPhase {
    /// Held in screening until a verdict or `deadline_ms`.
    Screening {
        /// Millisecond timestamp at which the gateway clock surfaces the ask.
        deadline_ms: u64,
    },
    /// Surfaced to the person in Decisions at `shown_at_ms`.
    Shown {
        /// Millisecond timestamp at which the ask became visible in Decisions.
        shown_at_ms: u64,
    },
    /// Already settled, replaced, or withdrawn.
    Settled,
}

/// Verdict requested by the decision helper's `decision_screen` tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreeningVerdictKind {
    /// Surface the ask to the person in Decisions.
    Surface,
    /// Return the ask to the coding agent.
    Return,
    /// Answer the ask with one of its choices.
    Answer,
}

/// Who settles an easy-to-undo ask when the person does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasyChoices {
    /// Nobody: every ask waits for the person.
    You,
    /// The recommended choice is picked once the wait is over.
    Wait,
    /// The decision helper may answer at once; the wait applies when it does not.
    Helper,
}

impl EasyChoices {
    /// The stored and published name (`O(1)` time/space).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Wait => "wait",
            Self::Helper => "helper",
        }
    }

    /// Read a stored or published name (`O(1)` time/space).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "you" => Some(Self::You),
            "wait" => Some(Self::Wait),
            "helper" => Some(Self::Helper),
            _ => None,
        }
    }

    /// Whether the recommended choice is picked after the wait (`O(1)` time/space).
    #[must_use]
    pub const fn picks_after_wait(self) -> bool {
        !matches!(self, Self::You)
    }

    /// Whether the helper may answer, given whether it screens asks (`O(1)` time/space).
    #[must_use]
    pub const fn helper_answers(self, screen_on: bool) -> bool {
        screen_on && matches!(self, Self::Helper)
    }
}

/// Outcome of applying a helper screening verdict to an ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreeningVerdictResult {
    /// The ask transitions from screening to shown at `shown_at_ms`.
    Surfaced {
        /// Millisecond timestamp at which the ask became visible in Decisions.
        shown_at_ms: u64,
    },
    /// The ask is still screening, so `decision.settle` decides the return.
    ReturnEligible,
    /// The ask was no longer screening or not screenable; verdict is dropped.
    DroppedLate,
    /// The ask is still screening, so `decision.settle` decides the answer.
    AnswerEligible,
}

/// Effective helper capabilities for deciding whether an ask enters screening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelperCapabilities {
    /// Whether helper screening is turned on for this person and project.
    pub screen_on: bool,
    /// Whether a healthy helper runtime is available and within budget.
    pub helper_available: bool,
}

/// Aggregate helper prediction agreement over confirmed person decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AgreementCounts {
    /// Number of confirmed person decisions where the helper predicted the chosen option.
    pub guessed: u64,
    /// Number of confirmed person decisions with a recorded helper prediction.
    pub predicted: u64,
}

/// What the dispatcher does with one owed helper turn (`learn-<askId>` or `reason-<askId>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperTurnStep {
    /// Submit the turn under its stable id, then close it once accepted.
    Submit,
    /// Close it without a turn: the helper is off, or the retry window is over.
    CloseUnsent,
    /// Nothing is owed: the outcome is not confirmed or the turn is closed.
    Nothing,
}

/// Compute the initial screening phase and optional persisted deadline for a new ask (`O(1)` time/space).
#[must_use]
pub const fn initial_screening_state(
    kind: AskScreeningKind,
    caps: HelperCapabilities,
    asked_at_ms: u64,
) -> (ScreeningPhase, Option<u64>) {
    let screenable = matches!(kind, AskScreeningKind::Decision);
    if screenable && caps.screen_on && caps.helper_available {
        let deadline_ms = asked_at_ms.saturating_add(SCREENING_TIMEOUT_MS);
        (ScreeningPhase::Screening { deadline_ms }, Some(deadline_ms))
    } else {
        (
            ScreeningPhase::Shown {
                shown_at_ms: asked_at_ms,
            },
            None,
        )
    }
}

/// Surface a screening ask when `now_ms` reaches its deadline (`O(1)` time/space).
#[must_use]
pub const fn sweep_screening_deadline(phase: ScreeningPhase, now_ms: u64) -> Option<u64> {
    match phase {
        ScreeningPhase::Screening { deadline_ms } if now_ms >= deadline_ms => Some(now_ms),
        _ => None,
    }
}

/// Apply one helper screening verdict against the current phase (`O(1)` time/space).
#[must_use]
pub const fn apply_screening_verdict(
    phase: ScreeningPhase,
    kind: AskScreeningKind,
    verdict: ScreeningVerdictKind,
    now_ms: u64,
) -> ScreeningVerdictResult {
    if !matches!(phase, ScreeningPhase::Screening { .. })
        || !matches!(kind, AskScreeningKind::Decision)
    {
        return ScreeningVerdictResult::DroppedLate;
    }
    match verdict {
        ScreeningVerdictKind::Surface => ScreeningVerdictResult::Surfaced {
            shown_at_ms: now_ms,
        },
        ScreeningVerdictKind::Return => ScreeningVerdictResult::ReturnEligible,
        ScreeningVerdictKind::Answer => ScreeningVerdictResult::AnswerEligible,
    }
}

/// Compute auto-pick due time strictly from `shown_at_ms`, returning `None` while unshown (`O(1)` time/space).
#[must_use]
pub const fn auto_pick_due_if_shown(
    shown_at_ms: Option<u64>,
    pause_end_ms: Option<u64>,
    wait_ms: u64,
) -> Option<u64> {
    match shown_at_ms {
        Some(shown) => Some(auto_pick_due_ms(shown, pause_end_ms, wait_ms)),
        None => None,
    }
}

/// Decide the next step for one owed helper turn (`O(1)` time/space).
#[must_use]
pub const fn next_helper_turn_step(
    owed: bool,
    closed: bool,
    helper_on: bool,
    owed_since_ms: u64,
    now_ms: u64,
) -> HelperTurnStep {
    if !owed || closed {
        HelperTurnStep::Nothing
    } else if !helper_on || now_ms.saturating_sub(owed_since_ms) >= HELPER_TURN_RETRY_WINDOW_MS {
        HelperTurnStep::CloseUnsent
    } else {
        HelperTurnStep::Submit
    }
}

/// Fold `(predicted_choice, actual_choice, settled_by_person)` rows into aggregate agreement (`O(n)` time, `O(1)` space).
#[must_use]
pub fn fold_agreement(rows: &[(Option<u8>, Option<u8>, bool)]) -> AgreementCounts {
    let mut guessed = 0u64;
    let mut predicted = 0u64;
    for &(pred, actual, by_person) in rows {
        if by_person {
            if let (Some(p), Some(a)) = (pred, actual) {
                predicted = predicted.saturating_add(1);
                if p == a {
                    guessed = guessed.saturating_add(1);
                }
            }
        }
    }
    AgreementCounts { guessed, predicted }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_and_rule_asks_bypass_screening() {
        let caps = HelperCapabilities {
            screen_on: true,
            helper_available: true,
        };
        assert_eq!(
            initial_screening_state(AskScreeningKind::Access, caps, 1_000),
            (ScreeningPhase::Shown { shown_at_ms: 1_000 }, None)
        );
        assert_eq!(
            initial_screening_state(AskScreeningKind::RuleQuestion, caps, 1_000),
            (ScreeningPhase::Shown { shown_at_ms: 1_000 }, None)
        );
        assert_eq!(
            initial_screening_state(AskScreeningKind::Decision, caps, 1_000),
            (
                ScreeningPhase::Screening {
                    deadline_ms: 21_000
                },
                Some(21_000)
            )
        );
    }

    #[test]
    fn deadline_sweep_and_verdicts_follow_the_screening_rules() {
        let phase = ScreeningPhase::Screening {
            deadline_ms: 21_000,
        };
        assert_eq!(sweep_screening_deadline(phase, 20_999), None);
        assert_eq!(sweep_screening_deadline(phase, 21_000), Some(21_000));
        assert_eq!(
            apply_screening_verdict(
                phase,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Return,
                5_000
            ),
            ScreeningVerdictResult::ReturnEligible
        );
        assert_eq!(
            apply_screening_verdict(
                phase,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Answer,
                5_000
            ),
            ScreeningVerdictResult::AnswerEligible
        );
        assert_eq!(
            apply_screening_verdict(
                ScreeningPhase::Settled,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Surface,
                5_000
            ),
            ScreeningVerdictResult::DroppedLate
        );
    }

    #[test]
    fn owed_helper_turns_are_submitted_until_closed_or_given_up() {
        use super::{next_helper_turn_step, HelperTurnStep, HELPER_TURN_RETRY_WINDOW_MS};
        assert_eq!(
            next_helper_turn_step(true, false, true, 1_000, 2_000),
            HelperTurnStep::Submit
        );
        assert_eq!(
            next_helper_turn_step(true, true, true, 1_000, 2_000),
            HelperTurnStep::Nothing
        );
        assert_eq!(
            next_helper_turn_step(false, false, true, 1_000, 2_000),
            HelperTurnStep::Nothing
        );
        assert_eq!(
            next_helper_turn_step(true, false, false, 1_000, 2_000),
            HelperTurnStep::CloseUnsent
        );
        assert_eq!(
            next_helper_turn_step(
                true,
                false,
                true,
                1_000,
                1_000 + HELPER_TURN_RETRY_WINDOW_MS
            ),
            HelperTurnStep::CloseUnsent
        );
    }

    #[test]
    fn agreement_fold_counts_only_person_decisions_with_predictions() {
        let rows = [
            (Some(0), Some(0), true),
            (Some(1), Some(0), true),
            (Some(0), Some(0), false),
            (None, Some(0), true),
            (Some(2), None, true),
        ];
        assert_eq!(
            fold_agreement(&rows),
            AgreementCounts {
                guessed: 1,
                predicted: 2
            }
        );
    }
}
