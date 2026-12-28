//! Durable submit and exact-turn Stop on the request control stream.
use super::{
    CreationInitializationFailure, CreationStorage, CreationStorageError, CreationTaskFault,
    MutationBinding, MutationFailure, MutationOutcome, MutationPlan, MutationReceipt,
    MutationStage, MutationTarget,
};
use crate::agent_execution::sessions::StorageError;
use std::sync::Arc;

/// Orders one durable submit or stop and supervises it after its caller disappears.
pub struct MutationCoordinator {
    storage: Arc<dyn CreationStorage>,
}
impl MutationCoordinator {
    /// Receive the shared request control storage.
    pub fn new(storage: Arc<dyn CreationStorage>) -> Self {
        Self { storage }
    }

    /// Save the binding and original attempt before the effect, then its result.
    /// Exact settled retries return the saved receipt after a current target check.
    /// A restored attempt returns [`MutationFailure::Interrupted`] and does not
    /// repeat the effect. Dropping a polled future leaves the operation running.
    ///
    /// # Errors
    /// A conflicting binding, storage failure, current target refusal, or attempted
    /// original effect without a saved terminal returns its distinct typed variant.
    pub async fn execute<T: MutationTarget + 'static>(
        &self,
        binding: MutationBinding,
        target: Arc<T>,
    ) -> Result<MutationReceipt, MutationFailure<T::Error>> {
        let storage = self.storage.clone();
        tokio::spawn(async move {
            let lease = storage
                .open_creation(
                    binding.actor().principal_id().into(),
                    binding.actor().request_id().into(),
                    true,
                )
                .await
                .map_err(MutationFailure::Storage)?
                .ok_or_else(|| {
                    MutationFailure::Storage(CreationStorageError::Storage(StorageError::Corrupt(
                        "command stream absent".into(),
                    )))
                })?;
            let saved = match lease.load_mutation(binding.actor().request_id()).await {
                Ok(saved) => saved,
                Err(CreationStorageError::ForeignRequest) => return Err(MutationFailure::Conflict),
                Err(error) => return Err(MutationFailure::Storage(error)),
            };
            let receipt = match saved {
                Some(saved) if saved.binding() != &binding => {
                    return Err(MutationFailure::Conflict)
                }
                Some(saved) => saved,
                None => {
                    let accepted = MutationReceipt::accepted(binding.clone());
                    lease
                        .save_mutation(accepted.clone())
                        .await
                        .map_err(stored_mutation)?;
                    accepted
                }
            };
            target
                .check(&binding, Some(receipt.stage()))
                .await
                .map_err(MutationFailure::Target)?;
            match receipt.stage() {
                MutationStage::Settled => Ok(receipt),
                MutationStage::Attempted => Err(MutationFailure::Interrupted(Box::new(receipt))),
                MutationStage::Accepted => {
                    match target
                        .classify(&binding)
                        .await
                        .map_err(MutationFailure::Target)?
                    {
                        plan @ (MutationPlan::AlreadyFinal
                        | MutationPlan::NoEffect
                        | MutationPlan::ModelChanged
                        | MutationPlan::AskChanged
                        | MutationPlan::AgentChanged) => {
                            let outcome = match plan {
                                MutationPlan::AskChanged => MutationOutcome::AskChanged,
                                MutationPlan::AlreadyFinal => MutationOutcome::AlreadyFinal,
                                MutationPlan::NoEffect => MutationOutcome::RefusedBeforeAttempt,
                                MutationPlan::ModelChanged => {
                                    MutationOutcome::ModelChangedBeforeAttempt
                                }
                                MutationPlan::AgentChanged => {
                                    MutationOutcome::AgentChangedBeforeAttempt
                                }
                                MutationPlan::Effect => unreachable!(),
                            };
                            let settled = receipt
                                .advance(MutationStage::Settled, Some(outcome))
                                .map_err(|error| MutationFailure::Storage(error.into()))?;
                            lease
                                .save_mutation(settled.clone())
                                .await
                                .map_err(stored_mutation)?;
                            target
                                .check(&binding, Some(settled.stage()))
                                .await
                                .map_err(MutationFailure::Target)?;
                            Ok(settled)
                        }
                        MutationPlan::Effect => {
                            let attempted = receipt
                                .advance(MutationStage::Attempted, None)
                                .map_err(|error| MutationFailure::Storage(error.into()))?;
                            lease
                                .save_mutation(attempted.clone())
                                .await
                                .map_err(stored_mutation)?;
                            let outcome =
                                target
                                    .effect(&binding)
                                    .await
                                    .map_err(|failure| match failure {
                                        CreationInitializationFailure::Target(error) => {
                                            MutationFailure::Target(error)
                                        }
                                        CreationInitializationFailure::TaskFault(fault) => {
                                            MutationFailure::TaskFault(fault)
                                        }
                                    })?;
                            let settled = attempted
                                .advance(MutationStage::Settled, Some(outcome))
                                .map_err(|error| MutationFailure::Storage(error.into()))?;
                            lease
                                .save_mutation(settled.clone())
                                .await
                                .map_err(stored_mutation)?;
                            target
                                .check(&binding, Some(settled.stage()))
                                .await
                                .map_err(MutationFailure::Target)?;
                            Ok(settled)
                        }
                    }
                }
            }
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }

    /// Read original progress without admitting an effect or appending records.
    /// The host checks current deletion before any saved receipt is returned.
    ///
    /// # Errors
    /// Same typed conflict, storage, or host refusal as [`Self::execute`].
    /// An absent principal or request returns `None`. An attempted record is
    /// returned as evidence and its effect is not performed.
    pub async fn lookup<T: MutationTarget>(
        &self,
        binding: &MutationBinding,
        target: &T,
    ) -> Result<Option<MutationReceipt>, MutationFailure<T::Error>> {
        let lease = self
            .storage
            .open_creation(
                binding.actor().principal_id().into(),
                binding.actor().request_id().into(),
                false,
            )
            .await
            .map_err(MutationFailure::Storage)?;
        let saved = match lease {
            Some(lease) => match lease.load_mutation(binding.actor().request_id()).await {
                Ok(saved) => saved,
                Err(CreationStorageError::ForeignRequest) => return Err(MutationFailure::Conflict),
                Err(error) => return Err(MutationFailure::Storage(error)),
            },
            None => None,
        };
        if saved
            .as_ref()
            .is_some_and(|saved| saved.binding() != binding)
        {
            return Err(MutationFailure::Conflict);
        }
        target
            .check(binding, saved.as_ref().map(MutationReceipt::stage))
            .await
            .map_err(MutationFailure::Target)?;
        Ok(saved)
    }
}

fn stored_mutation<E>(error: CreationStorageError) -> MutationFailure<E> {
    match error {
        CreationStorageError::ForeignRequest => MutationFailure::Conflict,
        other => MutationFailure::Storage(other),
    }
}
