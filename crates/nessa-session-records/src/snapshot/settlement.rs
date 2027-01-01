//! Explicit provider facts survive storage without decoding diagnostic error shapes.
use super::{
    errors::{decode_result, Outcome, SavedError},
    tools::corrupt,
};
use nessa_agent_ports::agent_execution::{
    providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ExecutionReportSource,
        FinalizedExecutionProjection, FinalizedExecutionSource, FinalizedFailureComponent,
        PromptUsage, ProviderSessionState, ResourceCleanup, UsageCost,
    },
    sessions::StorageError,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Settlement {
    Provider {
        result: Option<Result<Outcome, SavedError>>,
        failure: Option<SavedError>,
        attachment: Attachment,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<SavedUsage>,
    },
    LocalCancellation(Cleanup),
    PolicyStop {
        attachment: Attachment,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<SavedUsage>,
    },
    ProviderFinalized {
        result: Option<Result<Outcome, SavedError>>,
        resources: SavedResources,
        completion_failure: Option<SavedError>,
        projection: Vec<FinalizedComponent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<SavedUsage>,
    },
    LocalCancellationFinalized {
        resources: SavedResources,
        completion_failure: Option<SavedError>,
        projection: Vec<FinalizedComponent>,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SavedUsageCost {
    amount: String,
    currency: String,
}
/// The tokens, context window occupancy, and cost a prompt reported, saved with the settlement.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SavedUsage {
    prompt_id: i64,
    at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reasoning: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cache_read: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context_used: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cost: Option<SavedUsageCost>,
}
impl From<&PromptUsage> for SavedUsage {
    fn from(value: &PromptUsage) -> Self {
        Self {
            prompt_id: value.prompt_id(),
            at_ms: value.at_ms(),
            input: value.input(),
            output: value.output(),
            reasoning: value.reasoning(),
            cache_read: value.cache_read(),
            context_used: value.context_used(),
            context_size: value.context_size(),
            cost: value.cost().map(|cost| SavedUsageCost {
                amount: cost.amount().to_owned(),
                currency: cost.currency().to_owned(),
            }),
        }
    }
}
impl TryFrom<SavedUsage> for PromptUsage {
    type Error = StorageError;

    fn try_from(value: SavedUsage) -> Result<Self, Self::Error> {
        let cost = value
            .cost
            .map(|cost| {
                UsageCost::new(cost.amount, cost.currency)
                    .ok_or_else(|| corrupt("saved usage carries an invalid cost"))
            })
            .transpose()?;
        Self::from_parts(
            value.prompt_id,
            value.at_ms,
            value.input,
            value.output,
            value.reasoning,
            value.cache_read,
            value.context_used,
            value.context_size,
            cost,
        )
        .ok_or_else(|| corrupt("saved usage names no figures"))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum FinalizedComponent {
    Operation(SavedError),
    Audit,
    PermissionDeliveryAndAudit { delivery_error: SavedError },
    OperationOverflow,
    AuditOverflow,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Attachment {
    Usable,
    CleanupRequired,
    CleanupReported(Cleanup),
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cleanup {
    resources: SavedResources,
    audit: Result<(), SavedError>,
    operation_failure: Option<SavedError>,
    completion_failure: Option<SavedError>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum SavedResources {
    Confirmed { forced: bool },
    ReleasePending { forced: bool, failure: SavedError },
    Unconfirmed(SavedError),
}
impl From<CleanupReport> for Cleanup {
    fn from(value: CleanupReport) -> Self {
        Self {
            resources: encode_resources(value.resources()),
            audit: value.audit().clone().map_err(Into::into),
            operation_failure: value.operation_failure().cloned().map(Into::into),
            completion_failure: value.completion_failure().cloned().map(Into::into),
        }
    }
}
impl TryFrom<Cleanup> for CleanupReport {
    type Error = StorageError;

    fn try_from(value: Cleanup) -> Result<Self, Self::Error> {
        Ok(Self::new(
            decode_resources(value.resources)?,
            decode_result(value.audit)?,
        )
        .with_operation_failure(value.operation_failure.map(TryInto::try_into).transpose()?)
        .with_completion_failure(
            value
                .completion_failure
                .map(TryInto::try_into)
                .transpose()?,
        ))
    }
}
impl From<ProviderSessionState> for Attachment {
    fn from(value: ProviderSessionState) -> Self {
        match value {
            ProviderSessionState::Usable => Self::Usable,
            ProviderSessionState::CleanupRequired => Self::CleanupRequired,
            ProviderSessionState::CleanupReported(report) => Self::CleanupReported(report.into()),
        }
    }
}
impl TryFrom<Attachment> for ProviderSessionState {
    type Error = StorageError;

    fn try_from(value: Attachment) -> Result<Self, Self::Error> {
        Ok(match value {
            Attachment::Usable => Self::Usable,
            Attachment::CleanupRequired => Self::CleanupRequired,
            Attachment::CleanupReported(report) => Self::CleanupReported(report.try_into()?),
        })
    }
}
impl From<ExecutionReport> for Settlement {
    fn from(value: ExecutionReport) -> Self {
        let usage = value.usage().map(SavedUsage::from);
        if let Some((source, resources, completion_failure, projection)) = value.finalized_parts() {
            let resources = encode_resources(resources);
            let completion_failure = completion_failure.cloned().map(Into::into);
            let projection = projection
                .components()
                .iter()
                .cloned()
                .map(Into::into)
                .collect();
            return match source {
                FinalizedExecutionSource::Provider(result) => Self::ProviderFinalized {
                    result: result
                        .clone()
                        .map(|result| result.map(Into::into).map_err(Into::into)),
                    resources,
                    completion_failure,
                    projection,
                    usage,
                },
                FinalizedExecutionSource::LocalCancellation => Self::LocalCancellationFinalized {
                    resources,
                    completion_failure,
                    projection,
                },
            };
        }
        let (result, source, failure, attachment) = value
            .independent_parts()
            .expect("non-finalized report has independent authority");
        match source {
            ExecutionReportSource::Provider => Self::Provider {
                result: result
                    .cloned()
                    .map(|result| result.map(Into::into).map_err(Into::into)),
                failure: failure.cloned().map(Into::into),
                attachment: attachment.clone().into(),
                usage,
            },
            ExecutionReportSource::LocalCancellation => {
                let ProviderSessionState::CleanupReported(report) = attachment else {
                    unreachable!("local cancellation constructor retains its cleanup report")
                };
                Self::LocalCancellation(report.clone().into())
            }
            ExecutionReportSource::PolicyStop => Self::PolicyStop {
                attachment: attachment.clone().into(),
                usage,
            },
        }
    }
}
impl TryFrom<Settlement> for ExecutionReport {
    type Error = StorageError;

    fn try_from(value: Settlement) -> Result<Self, Self::Error> {
        Ok(match value {
            Settlement::Provider {
                result,
                failure,
                attachment,
                usage,
            } => Self::new(
                result.map(decode_result).transpose()?,
                failure.map(TryInto::try_into).transpose()?,
                attachment.try_into()?,
            )
            .with_usage(usage.map(TryInto::try_into).transpose()?),
            Settlement::LocalCancellation(report) => Self::cancelled_locally(report.try_into()?),
            Settlement::PolicyStop { attachment, usage } => {
                Self::stopped_by_policy(attachment.try_into()?)
                    .with_usage(usage.map(TryInto::try_into).transpose()?)
            }
            Settlement::ProviderFinalized {
                result,
                resources,
                completion_failure,
                projection,
                usage,
            } => Self::finalized_provider(
                result.map(decode_result).transpose()?,
                decode_resources(resources)?,
                completion_failure.map(TryInto::try_into).transpose()?,
                decode_projection(projection)?,
            )
            .with_usage(usage.map(TryInto::try_into).transpose()?),
            Settlement::LocalCancellationFinalized {
                resources,
                completion_failure,
                projection,
            } => Self::finalized_local_cancellation(
                decode_resources(resources)?,
                completion_failure.map(TryInto::try_into).transpose()?,
                decode_projection(projection)?,
            ),
        })
    }
}

impl From<FinalizedFailureComponent> for FinalizedComponent {
    fn from(value: FinalizedFailureComponent) -> Self {
        match value {
            FinalizedFailureComponent::Operation(error) => Self::Operation(error.into()),
            FinalizedFailureComponent::Audit => Self::Audit,
            FinalizedFailureComponent::PermissionDeliveryAndAudit { delivery_error } => {
                Self::PermissionDeliveryAndAudit {
                    delivery_error: delivery_error.into(),
                }
            }
            FinalizedFailureComponent::OperationOverflow => Self::OperationOverflow,
            FinalizedFailureComponent::AuditOverflow => Self::AuditOverflow,
        }
    }
}
impl TryFrom<FinalizedComponent> for FinalizedFailureComponent {
    type Error = StorageError;

    fn try_from(value: FinalizedComponent) -> Result<Self, Self::Error> {
        Ok(match value {
            FinalizedComponent::Operation(error) => Self::Operation(error.try_into()?),
            FinalizedComponent::Audit => Self::Audit,
            FinalizedComponent::PermissionDeliveryAndAudit { delivery_error } => {
                Self::PermissionDeliveryAndAudit {
                    delivery_error: delivery_error.try_into()?,
                }
            }
            FinalizedComponent::OperationOverflow => Self::OperationOverflow,
            FinalizedComponent::AuditOverflow => Self::AuditOverflow,
        })
    }
}
fn encode_resources(resources: &ResourceCleanup) -> SavedResources {
    match resources {
        ResourceCleanup::Confirmed(outcome) => SavedResources::Confirmed {
            forced: outcome.forced,
        },
        ResourceCleanup::ReleasePending { physical, failure } => SavedResources::ReleasePending {
            forced: physical.forced,
            failure: failure.clone().into(),
        },
        ResourceCleanup::Unconfirmed(error) => SavedResources::Unconfirmed(error.clone().into()),
    }
}
fn decode_resources(resources: SavedResources) -> Result<ResourceCleanup, StorageError> {
    Ok(match resources {
        SavedResources::Confirmed { forced } => ResourceCleanup::Confirmed(CloseOutcome { forced }),
        SavedResources::ReleasePending { forced, failure } => ResourceCleanup::ReleasePending {
            physical: CloseOutcome { forced },
            failure: failure.try_into()?,
        },
        SavedResources::Unconfirmed(error) => ResourceCleanup::Unconfirmed(error.try_into()?),
    })
}
fn decode_projection(
    projection: Vec<FinalizedComponent>,
) -> Result<FinalizedExecutionProjection, StorageError> {
    FinalizedExecutionProjection::new(
        projection
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_, StorageError>>()?,
    )
    .map_err(corrupt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;

    fn round_trip(report: ExecutionReport) -> ExecutionReport {
        let saved = serde_json::to_string(&Settlement::from(report)).unwrap();
        ExecutionReport::try_from(serde_json::from_str::<Settlement>(&saved).unwrap()).unwrap()
    }

    /// The counts are saved in the same settlement as the result they came
    /// with, whichever way the turn settled, and read back as they were.
    #[test]
    fn a_settlements_counts_are_saved_with_it() {
        let usage = PromptUsage::new(7, 1_700, Some(120), Some(30), None, Some(64));
        for report in [
            ExecutionReport::new(
                Some(Ok(ExecutionOutcome::Completed)),
                None,
                ProviderSessionState::Usable,
            ),
            ExecutionReport::stopped_by_policy(ProviderSessionState::Usable),
            ExecutionReport::finalized_provider(
                Some(Ok(ExecutionOutcome::Cancelled)),
                ResourceCleanup::Confirmed(CloseOutcome { forced: false }),
                None,
                FinalizedExecutionProjection::new(Vec::new()).unwrap(),
            ),
        ] {
            let report = report.with_usage(usage.clone());
            assert_eq!(round_trip(report.clone()), report);
            assert_eq!(round_trip(report).usage(), usage.as_ref());
        }
        let none = ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        );
        let saved = serde_json::to_value(Settlement::from(none.clone())).unwrap();
        assert!(saved["Provider"].get("usage").is_none(), "{saved}");
        assert_eq!(round_trip(none).usage(), None);
    }

    /// A saved count with nothing in it is not a count: it is refused rather
    /// than read back as an empty row.
    #[test]
    fn saved_counts_with_nothing_in_them_are_refused() {
        let saved = serde_json::json!({"Provider": {
            "result": null, "failure": null, "attachment": "Usable",
            "usage": {"promptId": 3, "atMs": 1}
        }});
        let settlement: Settlement = serde_json::from_value(saved).unwrap();
        assert!(ExecutionReport::try_from(settlement).is_err());
    }

    #[test]
    fn context_window_and_cost_survive_settlement_storage_even_without_token_counts() {
        let context_only = PromptUsage::from_parts(
            9,
            2_500,
            None,
            None,
            None,
            None,
            Some(18_400),
            Some(200_000),
            UsageCost::new("0.0425", "USD"),
        );
        let report = ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Completed)),
            None,
            ProviderSessionState::Usable,
        )
        .with_usage(context_only.clone());
        let restored = round_trip(report);
        assert_eq!(restored.usage(), context_only.as_ref());

        let invalid_cost = serde_json::json!({"Provider": {
            "result": null, "failure": null, "attachment": "Usable",
            "usage": {
                "promptId": 9,
                "atMs": 2500,
                "contextUsed": 100,
                "cost": {"amount": "bad amount", "currency": "USD"}
            }
        }});
        let settlement: Settlement = serde_json::from_value(invalid_cost).unwrap();
        assert!(ExecutionReport::try_from(settlement).is_err());
    }
}
