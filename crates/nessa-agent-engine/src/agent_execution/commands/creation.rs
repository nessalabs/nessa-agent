use super::{
    CreationBinding, CreationFailure, CreationInitializationFailure, CreationReceipt,
    CreationStage, CreationStorage, CreationStorageError, CreationTarget, CreationTaskFault,
};
use crate::agent_execution::sessions::StorageError;
use std::sync::Arc;

/// Orders one durable creation and supervises it after its caller disappears.
///
/// `create` retains the original lease and host initializer in one task. Runtime
/// shutdown can interrupt it; the saved `Attempted` then prevents blind replay.
/// This does not reconcile an external provider whose original outcome is unknown.
pub struct CreationCoordinator {
    storage: Arc<dyn CreationStorage>,
}
impl CreationCoordinator {
    /// Receive the shared control storage from composition or the host entry point.
    pub fn new(storage: Arc<dyn CreationStorage>) -> Self {
        Self { storage }
    }

    /// Save the binding and original attempt before initialization, then its result.
    /// Exact ready retries return the saved receipt after a current target check.
    /// Once this future has been polled and spawned its operation, dropping the
    /// waiting future leaves that same operation running. An unpolled future
    /// admits no work.
    ///
    /// # Errors
    /// A conflicting binding, storage failure, current target refusal, or attempted
    /// original effect without a saved terminal returns its distinct typed variant.
    pub async fn create<T: CreationTarget + 'static>(
        &self,
        binding: CreationBinding,
        target: Arc<T>,
    ) -> Result<CreationReceipt, CreationFailure<T::Error>> {
        let storage = self.storage.clone();
        tokio::spawn(async move {
            let lease = storage
                .open_creation(
                    binding.actor().principal_id().into(),
                    binding.actor().request_id().into(),
                    true,
                )
                .await
                .map_err(CreationFailure::Storage)?
                .ok_or_else(|| {
                    CreationFailure::Storage(CreationStorageError::Storage(StorageError::Corrupt(
                        "creation stream absent".into(),
                    )))
                })?;
            let saved = match lease.load(binding.actor().request_id()).await {
                Ok(saved) => saved,
                Err(CreationStorageError::ForeignRequest) => return Err(CreationFailure::Conflict),
                Err(error) => return Err(CreationFailure::Storage(error)),
            };
            let receipt = match saved {
                Some(saved) if saved.binding() != &binding => {
                    return Err(CreationFailure::Conflict)
                }
                Some(saved) => saved,
                None => {
                    let accepted = CreationReceipt::accepted(binding.clone());
                    lease.save(accepted.clone()).await.map_err(stored)?;
                    accepted
                }
            };
            target
                .check(&binding, Some(receipt.stage()))
                .await
                .map_err(CreationFailure::Target)?;
            match receipt.stage() {
                CreationStage::Ready => Ok(receipt),
                CreationStage::Attempted => Err(CreationFailure::Interrupted(Box::new(receipt))),
                CreationStage::Accepted => {
                    let attempted = receipt
                        .advance(CreationStage::Attempted)
                        .map_err(|error| CreationFailure::Storage(error.into()))?;
                    lease.save(attempted.clone()).await.map_err(stored)?;
                    target
                        .initialize(&binding)
                        .await
                        .map_err(|failure| match failure {
                            CreationInitializationFailure::Target(error) => {
                                CreationFailure::Target(error)
                            }
                            CreationInitializationFailure::TaskFault(fault) => {
                                CreationFailure::TaskFault(fault)
                            }
                        })?;
                    let ready = attempted
                        .advance(CreationStage::Ready)
                        .map_err(|error| CreationFailure::Storage(error.into()))?;
                    lease.save(ready.clone()).await.map_err(stored)?;
                    target
                        .check(&binding, Some(ready.stage()))
                        .await
                        .map_err(CreationFailure::Target)?;
                    Ok(ready)
                }
            }
        })
        .await
        .map_err(|error| CreationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }

    /// Read original progress without admitting initialization or appending records.
    /// The host checks current deletion before any saved receipt is returned.
    ///
    /// # Errors
    /// Same typed conflict, storage or host refusal as [`Self::create`]. An absent
    /// principal/request returns `None`; an attempted record is returned as evidence
    /// with `CreationStage::Attempted`, without performing its external action.
    pub async fn lookup<T: CreationTarget>(
        &self,
        binding: &CreationBinding,
        target: &T,
    ) -> Result<Option<CreationReceipt>, CreationFailure<T::Error>> {
        let lease = self
            .storage
            .open_creation(
                binding.actor().principal_id().into(),
                binding.actor().request_id().into(),
                false,
            )
            .await
            .map_err(CreationFailure::Storage)?;
        let saved = match lease {
            Some(lease) => match lease.load(binding.actor().request_id()).await {
                Ok(saved) => saved,
                Err(CreationStorageError::ForeignRequest) => return Err(CreationFailure::Conflict),
                Err(error) => return Err(CreationFailure::Storage(error)),
            },
            None => None,
        };
        if saved
            .as_ref()
            .is_some_and(|saved| saved.binding() != binding)
        {
            return Err(CreationFailure::Conflict);
        }
        target
            .check(binding, saved.as_ref().map(CreationReceipt::stage))
            .await
            .map_err(CreationFailure::Target)?;
        Ok(saved)
    }
}

fn stored<E>(error: CreationStorageError) -> CreationFailure<E> {
    match error {
        CreationStorageError::ForeignRequest => CreationFailure::Conflict,
        other => CreationFailure::Storage(other),
    }
}
