//! Pure Phase 5 decision-helper screening, deadline, dispatch, and agreement logic.

use crate::decision_voice_lease::auto_pick_due_ms;

/// Screening timeout in milliseconds before the gateway clock surfaces an ask (20 seconds).
pub const SCREENING_TIMEOUT_MS: u64 = 20_000;

/// Maximum helper notes kept per person and project.
pub const MAX_HELPER_NOTES: usize = 64;

/// Maximum UTF-8 byte length of a stored helper note.
pub const MAX_HELPER_NOTE_BYTES: usize = 240;

/// Maximum UTF-8 byte length of a helper return reason or screening note.
pub const MAX_SCREENING_REASON_BYTES: usize = 240;

/// Maximum UTF-8 byte length of a helper one-line "why you" summary.
pub const MAX_WHY_YOU_BYTES: usize = 160;

/// Maximum UTF-8 byte length of a helper stakes label.
pub const MAX_STAKES_BYTES: usize = 32;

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
    /// Answer the ask automatically (disabled until Phase 6).
    Answer,
}

/// Outcome of applying a helper screening verdict to an ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreeningVerdictResult {
    /// The ask transitions from screening to shown at `shown_at_ms`.
    Surfaced {
        /// Millisecond timestamp at which the ask became visible in Decisions.
        shown_at_ms: u64,
    },
    /// The helper return is eligible to settle through `decision.settle`.
    Returned,
    /// The ask was no longer screening or not screenable; verdict is dropped.
    DroppedLate,
    /// The requested verdict is disabled by settings or phase rules.
    RejectedDisabled,
}

/// Effective helper capabilities for deciding whether an ask enters screening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelperCapabilities {
    /// Whether helper screening is turned on for this person and project.
    pub screen_on: bool,
    /// Whether helper returning is turned on for this person and project.
    pub send_back_on: bool,
    /// Whether helper answering is turned on (always false in Phase 5).
    pub answer_on: bool,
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

/// Decision for whether a one-shot helper turn (`learn-<askId>` or `reason-<askId>`) may dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnDispatchDecision {
    /// Dispatch the helper turn now.
    Send,
    /// Skip because the turn was already dispatched for this ask.
    SkipAlreadySent,
    /// Skip because the precondition (confirmed outcome or saved reason) is not met.
    SkipNotConfirmed,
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

/// Apply one helper screening verdict against the current phase and settings (`O(1)` time/space).
#[must_use]
pub const fn apply_screening_verdict(
    phase: ScreeningPhase,
    kind: AskScreeningKind,
    verdict: ScreeningVerdictKind,
    send_back_on: bool,
    _answer_on: bool,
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
        ScreeningVerdictKind::Return => {
            if send_back_on {
                ScreeningVerdictResult::Returned
            } else {
                ScreeningVerdictResult::RejectedDisabled
            }
        }
        ScreeningVerdictKind::Answer => ScreeningVerdictResult::RejectedDisabled,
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

/// Report whether an ask is visible in the Decisions queue (`O(1)` time/space).
#[must_use]
pub const fn is_ask_visible_in_queue(shown_at_ms: Option<u64>) -> bool {
    shown_at_ms.is_some()
}

/// Report whether an actor may settle an ask given its `shown_at_ms` visibility (`O(1)` time/space).
#[must_use]
pub const fn can_settle_given_shown(
    is_chat: bool,
    is_helper_return: bool,
    shown_at_ms: Option<u64>,
) -> bool {
    match shown_at_ms {
        Some(_) => !is_helper_return,
        None => is_chat || is_helper_return,
    }
}

/// Decide whether `learn-<askId>` may dispatch (`O(1)` time/space).
#[must_use]
pub const fn can_dispatch_learn(
    is_confirmed_outcome: bool,
    already_sent: bool,
) -> TurnDispatchDecision {
    if !is_confirmed_outcome {
        TurnDispatchDecision::SkipNotConfirmed
    } else if already_sent {
        TurnDispatchDecision::SkipAlreadySent
    } else {
        TurnDispatchDecision::Send
    }
}

/// Decide whether `reason-<askId>` may dispatch (`O(1)` time/space).
#[must_use]
pub const fn can_dispatch_reason(has_reason: bool, already_sent: bool) -> TurnDispatchDecision {
    if !has_reason {
        TurnDispatchDecision::SkipNotConfirmed
    } else if already_sent {
        TurnDispatchDecision::SkipAlreadySent
    } else {
        TurnDispatchDecision::Send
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

/// Check whether a helper note's topic key matches a newly confirmed rule topic key (`O(n)` time, `O(1)` space).
#[must_use]
pub fn note_matches_rule_topic(note_topic_key: Option<&str>, rule_topic_key: &str) -> bool {
    match note_topic_key {
        Some(key) if !key.is_empty() && !rule_topic_key.is_empty() => key == rule_topic_key,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_and_rule_asks_bypass_screening() {
        let caps = HelperCapabilities {
            screen_on: true,
            send_back_on: true,
            answer_on: false,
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
    fn deadline_sweep_and_verdicts_follow_phase_5_rules() {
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
                false,
                false,
                5_000
            ),
            ScreeningVerdictResult::RejectedDisabled
        );
        assert_eq!(
            apply_screening_verdict(
                phase,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Return,
                true,
                false,
                5_000
            ),
            ScreeningVerdictResult::Returned
        );
        assert_eq!(
            apply_screening_verdict(
                phase,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Answer,
                true,
                true,
                5_000
            ),
            ScreeningVerdictResult::RejectedDisabled
        );
        assert_eq!(
            apply_screening_verdict(
                ScreeningPhase::Settled,
                AskScreeningKind::Decision,
                ScreeningVerdictKind::Surface,
                true,
                false,
                5_000
            ),
            ScreeningVerdictResult::DroppedLate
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
