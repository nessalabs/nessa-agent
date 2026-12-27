use crate::gateway::application::{GatewayReconciliationProgress, ReconciliationHistoryFact};
use crate::gateway::domain::value_objects::RetirementRefusal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::gateway::infrastructure) enum RetirementFailure {
    Refused {
        refusal: RetirementRefusal,
        message: String,
    },
    Unanswered(String),
}
impl std::fmt::Display for RetirementFailure {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused { refusal, message } => {
                write!(output, "{message} (refusal: {})", refusal.name())
            }
            Self::Unanswered(message) => output.write_str(message),
        }
    }
}
impl From<String> for RetirementFailure {
    fn from(message: String) -> Self {
        Self::Unanswered(message)
    }
}
impl From<&str> for RetirementFailure {
    fn from(message: &str) -> Self {
        Self::Unanswered(message.to_owned())
    }
}

pub(in crate::gateway::infrastructure) fn refusal_read(
    name: Option<&str>,
    attributed: bool,
    failed: bool,
) -> RetirementRefusal {
    if attributed && failed {
        RetirementRefusal::named(name)
    } else {
        RetirementRefusal::NotConfirmed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gateway::infrastructure) enum StopAllowedBy {
    Retirement,
    RefusalDataMissing,
}

pub(in crate::gateway::infrastructure) fn stop_allowed_after(
    progress: &dyn GatewayReconciliationProgress,
    service: &str,
    retired: Result<(), RetirementFailure>,
) -> Result<StopAllowedBy, RetirementFailure> {
    match retired {
        Ok(()) => {
            progress.history_observed(ReconciliationHistoryFact::RetirementAcknowledged);
            Ok(StopAllowedBy::Retirement)
        }
        Err(RetirementFailure::Refused {
            refusal: RetirementRefusal::DataMissing,
            message,
        }) => {
            eprintln!(
                "[nessa] Stopping gateway {service} itself: nothing it started is still running and its conversation data is gone, so it cannot retire ({message})"
            );
            progress.history_observed(ReconciliationHistoryFact::RetirementRefusedDataMissing);
            Ok(StopAllowedBy::RefusalDataMissing)
        }
        Err(failure) => Err(failure),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gateway::application::{
        GatewayError, GatewayReconciliationIntent, ReconciliationHistoryFact,
    };
    use crate::gateway::domain::value_objects::{
        AuditDeliveryReceipt, LifecycleCommandResult, LifecycleObservation,
        LifecycleObservationSource, LifecyclePlanStep, ReconciliationIncarnation,
    };
    use std::sync::Mutex;

    #[derive(Default)]
    struct Facts(Mutex<Vec<ReconciliationHistoryFact>>);

    impl GatewayReconciliationProgress for Facts {
        fn readiness_invalidated(&self) {}
        fn intent_admitted(&self, _: GatewayReconciliationIntent) -> Result<(), GatewayError> {
            Ok(())
        }
        fn history_observed(&self, fact: ReconciliationHistoryFact) {
            self.0.lock().unwrap().push(fact);
        }
        fn effect_planned(
            &self,
            _: &str,
            _: &LifecyclePlanStep,
            _: &[LifecyclePlanStep],
        ) -> Result<AuditDeliveryReceipt, GatewayError> {
            unreachable!("the decision plans nothing")
        }
        fn effect_completed(
            &self,
            _: &str,
            _: &str,
            _: &LifecycleCommandResult,
        ) -> Result<AuditDeliveryReceipt, GatewayError> {
            unreachable!("the decision completes nothing")
        }
        fn physical_observed(
            &self,
            _: &LifecycleObservationSource,
            _: Option<ReconciliationIncarnation>,
            _: bool,
        ) -> Result<LifecycleObservation, GatewayError> {
            unreachable!("the decision observes nothing")
        }
    }

    #[test]
    fn a_refusal_name_counts_only_on_an_attributed_failed_retirement() {
        let refusal = |attributed, failed| refusal_read(Some("data_missing"), attributed, failed);
        assert_eq!(refusal(true, true), RetirementRefusal::DataMissing);
        for (attributed, failed) in [(false, true), (true, false), (false, false)] {
            assert_eq!(
                refusal(attributed, failed),
                RetirementRefusal::NotConfirmed,
                "attributed={attributed} failed={failed}"
            );
        }
    }

    #[test]
    fn only_a_retirement_or_missing_data_allows_the_stop() {
        let answer = |retired| {
            let facts = Facts::default();
            let allowed = stop_allowed_after(&facts, "gui/501/so.nessa.gateway.prod", retired);
            (allowed, facts.0.into_inner().unwrap())
        };
        let refused = |refusal| RetirementFailure::Refused {
            refusal,
            message: "Gateway retirement was not acknowledged".into(),
        };

        assert_eq!(
            answer(Ok(())),
            (
                Ok(StopAllowedBy::Retirement),
                vec![ReconciliationHistoryFact::RetirementAcknowledged]
            )
        );
        assert_eq!(
            answer(Err(refused(RetirementRefusal::DataMissing))),
            (
                Ok(StopAllowedBy::RefusalDataMissing),
                vec![ReconciliationHistoryFact::RetirementRefusedDataMissing]
            )
        );
        for preserved in [
            refused(RetirementRefusal::NotConfirmed),
            RetirementFailure::Unanswered("acknowledgement timed out".into()),
        ] {
            let (allowed, facts) = answer(Err(preserved.clone()));
            assert_eq!(allowed, Err(preserved));
            assert!(facts.is_empty());
        }
        assert!(refused(RetirementRefusal::DataMissing)
            .to_string()
            .ends_with("(refusal: data_missing)"));
    }
}
