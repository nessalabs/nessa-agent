//! The one place an effect attempt becomes a stored outcome.
//!
//! A settled record is returned unchanged. `Refused` is stored only for an
//! attempt that did not run.

use super::{EffectOutcome, Refusal};
use crate::identity::RequestId;

/// What the host observed for a request that has no stored outcome yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectAttempt<T> {
    /// The effect ran and the answer was delivered.
    Delivered(T),
    /// The host decided not to run the effect.
    Refused(Refusal),
    /// The deadline passed, or the answer was lost.
    ///
    /// `ran` is true only when the effect may already have landed.
    Unconfirmed {
        /// Whether the effect may already have landed.
        ran: bool,
    },
}

/// The stored outcome of one request, and whether its effect ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectRecord<T> {
    ran: bool,
    outcome: EffectOutcome<T>,
}

impl<T> EffectRecord<T> {
    /// Whether the effect ran.
    pub fn ran(&self) -> bool {
        self.ran
    }

    /// The outcome to report for this request.
    pub fn outcome(&self) -> &EffectOutcome<T> {
        &self.outcome
    }
}

/// Store `attempt` for `request`, or keep `existing` when this request is already settled.
///
/// A record passed in is returned as it is, including when `request` is a
/// different id: this function does not overwrite a settled effect.
pub fn settle<T: Clone>(
    existing: Option<&EffectRecord<T>>,
    request: &RequestId,
    attempt: EffectAttempt<T>,
) -> EffectRecord<T> {
    if let Some(existing) = existing {
        return existing.clone();
    }
    match attempt {
        EffectAttempt::Delivered(body) => EffectRecord {
            ran: true,
            outcome: EffectOutcome::Ok {
                request: request.clone(),
                body,
            },
        },
        EffectAttempt::Refused(reason) => EffectRecord {
            ran: false,
            outcome: EffectOutcome::Refused {
                request: request.clone(),
                reason,
            },
        },
        EffectAttempt::Unconfirmed { ran } => EffectRecord {
            ran,
            outcome: EffectOutcome::Unconfirmed {
                request: request.clone(),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{settle, EffectAttempt, EffectOutcome, EffectRecord, Refusal};
    use crate::identity::RequestId;

    fn request(text: &str) -> RequestId {
        RequestId::parse(text).expect("request id")
    }

    fn reason_code(reason: Refusal) -> u8 {
        match reason {
            Refusal::DocumentMismatch => 1,
            Refusal::TabNotLive => 2,
            Refusal::RevisionNotApplied => 3,
            Refusal::UnknownTab => 4,
            Refusal::RequestConflict => 5,
            Refusal::EmptyAct => 6,
        }
    }

    fn attempts() -> Vec<EffectAttempt<u8>> {
        let mut attempts = vec![
            EffectAttempt::Delivered(0),
            EffectAttempt::Delivered(1),
            EffectAttempt::Unconfirmed { ran: false },
            EffectAttempt::Unconfirmed { ran: true },
        ];
        for reason in [
            Refusal::DocumentMismatch,
            Refusal::TabNotLive,
            Refusal::RevisionNotApplied,
            Refusal::UnknownTab,
            Refusal::RequestConflict,
            Refusal::EmptyAct,
        ] {
            let _ = reason_code(reason);
            attempts.push(EffectAttempt::Refused(reason));
        }
        attempts
    }

    #[test]
    fn prop_bcon_005_settled_answer_never_changes() {
        let requests = [request("1"), request("2")];
        let attempts = attempts();
        for request in &requests {
            for attempt in &attempts {
                let first: EffectRecord<u8> = settle(None, request, attempt.clone());
                assert_eq!(first.outcome().request(), request);
                if first.ran() {
                    assert!(!matches!(first.outcome(), EffectOutcome::Refused { .. }));
                }
                if matches!(first.outcome(), EffectOutcome::Refused { .. }) {
                    assert!(!first.ran());
                }
                if let EffectAttempt::Delivered(body) = attempt {
                    assert!(first.ran());
                    assert!(matches!(
                        first.outcome(),
                        EffectOutcome::Ok { body: got, .. } if got == body
                    ));
                }
                for other in &requests {
                    for second in &attempts {
                        let again = settle(Some(&first), other, second.clone());
                        assert_eq!(again, first);
                    }
                }
            }
        }
    }
}
