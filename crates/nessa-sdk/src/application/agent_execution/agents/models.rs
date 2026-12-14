//! A live model choice changes the next binding without replacing an active invocation.

use super::lifecycle::WorkPermit;
use super::{Agent, AgentError};
use crate::application::agent_execution::executions::{
    ConfigurationControl, ConfigurationControlRequest, ConfigurationControlStage,
    ExecutionAuditRecord,
};
use crate::application::agent_execution::{
    caller_wake::{contain_caller_wake, CallerWaiter},
    permissions::ActionContext,
    providers::{
        AgentProvider, ModelChange, ModelChangeCause, ModelChangeEffect, ModelChangeTiming,
        ModelConfiguration, ProviderIdentity, ProviderOperationFailure, ProviderOperationResult,
        ProviderOperationStage, ProviderSessionState,
    },
};
use std::{
    future::{poll_fn, Future},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
    task::Poll,
};
impl Agent {
    pub(super) fn configuration_control(
        &self,
        permit: &WorkPermit,
        actor: ActionContext,
        request: ConfigurationControlRequest,
    ) -> ConfigurationControl {
        ConfigurationControl::new(
            self.inner.manager.id().clone(),
            format!(
                "{}:{}",
                self.inner.instance_id,
                permit.provider_generation()
            ),
            actor,
            self.provider_identity(),
            ModelConfiguration::new(self.approval_mode(), self.effort_level()),
            request,
        )
    }
    pub(super) async fn audit_configuration_control<T>(
        &self,
        permit: &WorkPermit,
        control: ConfigurationControl,
        operation: impl Future<Output = ProviderOperationResult<T>>,
        acknowledgement: impl FnOnce(&T) -> (ProviderIdentity, ModelConfiguration),
    ) -> ProviderOperationResult<T> {
        let requested = control.record(ConfigurationControlStage::Requested, None, None);
        let is_model = matches!(requested.request(), ConfigurationControlRequest::Model(_));
        let changes_configuration = match requested.request() {
            ConfigurationControlRequest::Model(_) => true,
            ConfigurationControlRequest::ApprovalMode(mode) => {
                requested.before_configuration().approval_mode() != Some(*mode)
            }
        };
        let before_effect = |error: AgentError, cause: ModelChangeCause| {
            if is_model {
                ProviderOperationFailure::before_effect_with_cause(error, cause)
            } else {
                ProviderOperationFailure::before_effect(error)
            }
        };
        self.inner
            .lifecycle
            .record_attachment_audit(ExecutionAuditRecord::ConfigurationControlled(requested))
            .await
            .map_err(|error| before_effect(error, ModelChangeCause::Audit))?;
        // The audit owner supervises callbacks beyond the native operation port,
        // including factory normalization, retention and final acknowledgement.
        let operation = async {
            if changes_configuration {
                permit
                    .require_no_unstarted_work()
                    .map_err(|error| before_effect(error, ModelChangeCause::UnstartedWork))?;
            }
            let value = operation.await?;
            let acknowledged = acknowledgement(&value);
            Ok::<_, ProviderOperationFailure>((value, acknowledged))
        };
        let panicked = || {
            self.inner
                .lifecycle
                .record_control_state(permit, &ProviderSessionState::CleanupRequired);
            let failure = ProviderOperationFailure::new(
                AgentError::SubmissionUnresolved,
                ProviderSessionState::CleanupRequired,
            );
            if is_model {
                failure.with_model_change_cause(ModelChangeCause::Interrupted)
            } else {
                failure
            }
        };
        let result = supervise_control(operation, panicked).await;
        let result = match result {
            Err(failure) if failure.stage() == ProviderOperationStage::EffectUncertain => {
                self.inner
                    .lifecycle
                    .record_control_state(permit, &ProviderSessionState::CleanupRequired);
                Err(failure.fenced())
            }
            result => result,
        };
        let cause = result
            .as_ref()
            .err()
            .and_then(ProviderOperationFailure::model_change_cause);
        let (stage, acknowledged) = match &result {
            Ok((_, acknowledged)) => (
                ConfigurationControlStage::Applied,
                Some(acknowledged.clone()),
            ),
            Err(failure) if failure.stage() == ProviderOperationStage::BeforeEffect => {
                (ConfigurationControlStage::Refused, None)
            }
            Err(_) => (ConfigurationControlStage::Failed, None),
        };
        if let Err(audit) = self
            .inner
            .lifecycle
            .record_attachment_audit(ExecutionAuditRecord::ConfigurationControlled(
                control.record(stage, cause, acknowledged),
            ))
            .await
        {
            self.inner
                .lifecycle
                .record_control_state(permit, &ProviderSessionState::CleanupRequired);
            let error = match result {
                Ok(_) => audit,
                Err(failure) => AgentError::MultipleOperationFailures {
                    first_error: Box::new(failure.into_error()),
                    subsequent_error: Box::new(audit),
                },
            };
            let failure =
                ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired);
            return Err(if is_model {
                failure.with_model_change_cause(ModelChangeCause::Audit)
            } else {
                failure
            });
        }
        result.map(|(value, _)| value)
    }
    pub(super) async fn acknowledge_configuration(
        &self,
        permit: &WorkPermit,
        control: &ConfigurationControl,
        identity: ProviderIdentity,
        configuration: ModelConfiguration,
    ) -> ProviderOperationResult<()> {
        let record = control.record(
            ConfigurationControlStage::Acknowledged,
            None,
            Some((identity, configuration)),
        );
        let is_model = matches!(record.request(), ConfigurationControlRequest::Model(_));
        self.inner
            .lifecycle
            .record_attachment_audit(ExecutionAuditRecord::ConfigurationControlled(record))
            .await
            .map_err(|error| {
                self.inner
                    .lifecycle
                    .record_control_state(permit, &ProviderSessionState::CleanupRequired);
                let failure =
                    ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired);
                if is_model {
                    failure.with_model_change_cause(ModelChangeCause::Audit)
                } else {
                    failure
                }
            })
    }
    pub(super) fn configured_provider(
        &self,
        configuration: &ModelConfiguration,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        let provider = self.current_provider();
        if provider.approval_mode() == configuration.approval_mode()
            && provider.effort_level().as_ref() == configuration.effort_level()
        {
            return Ok(provider);
        }
        configuration.configured_provider(provider.as_ref(), self.inner.traces.clone())
    }
    pub(super) fn retain_configuration(
        &self,
        configuration: &ModelConfiguration,
    ) -> Result<(), AgentError> {
        let provider = self.configured_provider(configuration)?;
        *self.inner.provider.write().expect("current model binding") = provider;
        Ok(())
    }
    /// Apply and verify a same-provider model choice on the existing native session.
    ///
    /// The provider decides the application boundary ([`ModelChangeTiming`]),
    /// returned in the complete acknowledged [`ModelChangeEffect`]. Existing
    /// turn IDs and trace identity remain intact. The owned control task runs
    /// to settlement even if the caller drops the returned future. Admissions
    /// and other configuration controls are serialized by the scheduler lock.
    ///
    /// # Errors
    /// Every [`ProviderOperationFailure`] carries three independent facts:
    /// - The [`ProviderOperationFailure::stage`] is [`ProviderOperationStage::BeforeEffect`]
    ///   only when local validation or this dispatch's adapter proved nothing
    ///   was sent to the provider. Replayed refusal evidence is treated as
    ///   [`ModelChangeCause::Interrupted`] with uncertain effect.
    ///   [`ProviderOperationStage::EffectUncertain`] applies to each
    ///   failure after native control entry, including JSON-RPC errors,
    ///   timeouts, audit/storage errors, and panics.
    /// - The [`ProviderOperationFailure::model_change_cause`] is a [`ModelChangeCause`]
    ///   naming the exact typed cause (`LiveChangeUnsupported`,
    ///   `ProviderDeclined`, `ProviderAnswer`, `Audit`, `UnstartedWork`,
    ///   `InvalidConfiguration`, `OtherContext`, `ToolsUnsupported`,
    ///   `Persistence`, or `Interrupted`).
    /// - The [`ProviderOperationFailure::session_state`] is [`ProviderSessionState::Usable`]
    ///   for pre-send [`ProviderOperationStage::BeforeEffect`] refusals (which
    ///   leave the active generation unfenced and ready for further work), and
    ///   [`ProviderSessionState::CleanupRequired`] for
    ///   [`ProviderOperationStage::EffectUncertain`] failures (which fence the
    ///   generation until explicit cleanup).
    ///
    /// Unstarted admitted input (queued, selected, or preparing work) returns
    /// [`AgentError::Busy`] with [`ModelChangeCause::UnstartedWork`] before
    /// native effect; an already-executing native turn still permits supported
    /// model control. If an admitted owner panics, the returned
    /// [`AgentError::SubmissionUnresolved`] carries
    /// [`ProviderOperationStage::EffectUncertain`],
    /// [`ModelChangeCause::Interrupted`], and
    /// [`ProviderSessionState::CleanupRequired`].
    pub async fn set_model(
        &self,
        target: Arc<dyn AgentProvider>,
        actor: ActionContext,
    ) -> ProviderOperationResult<ModelChangeEffect> {
        let agent = self.clone();
        contain_caller_wake(
            CallerWaiter::ModelChange(self.inner.manager.id().clone()),
            tokio::spawn(async move { agent.change_model(target, actor).await }),
        )
        .await
        .unwrap_or_else(|_| {
            Err(ProviderOperationFailure::new(
                AgentError::SubmissionUnresolved,
                ProviderSessionState::CleanupRequired,
            )
            .with_model_change_cause(ModelChangeCause::Interrupted))
        })
    }
    async fn change_model(
        &self,
        target: Arc<dyn AgentProvider>,
        actor: ActionContext,
    ) -> ProviderOperationResult<ModelChangeEffect> {
        let _scheduler = self.inner.scheduler.lock().await;
        let permit = self.inner.lifecycle.accept_control().map_err(|error| {
            ProviderOperationFailure::before_effect_with_cause(error, ModelChangeCause::Interrupted)
        })?;
        let control = self.configuration_control(
            &permit,
            actor.clone(),
            ConfigurationControlRequest::Model(target.identity()),
        );
        self.audit_configuration_control(
            &permit,
            control.clone(),
            self.change_model_on(&permit, &control, target, actor),
            |effect| (effect.identity().clone(), effect.configuration()),
        )
        .await
    }
    async fn change_model_on(
        &self,
        permit: &WorkPermit,
        control: &ConfigurationControl,
        target: Arc<dyn AgentProvider>,
        actor: ActionContext,
    ) -> ProviderOperationResult<ModelChangeEffect> {
        let prior = self.current_provider();
        let change = ModelChange::between(prior.as_ref(), target.as_ref()).map_err(|refusal| {
            let (cause, error) = refusal.into_parts();
            ProviderOperationFailure::before_effect_with_cause(error, cause)
        })?;
        let active_initiation = if let Some(id) = self.inner.lifecycle.active() {
            self.inner.manager.initiation_of(&id).await
        } else {
            None
        };
        if let Some(initiation) = &active_initiation {
            super::agent::checked_tools_unsupported(initiation, target.approval_mode()).map_err(
                |error| {
                    ProviderOperationFailure::before_effect_with_cause(
                        error,
                        ModelChangeCause::ToolsUnsupported,
                    )
                },
            )?;
        }
        let attached = self
            .inner
            .lifecycle
            .attached_provider(permit)
            .map_err(|error| {
                ProviderOperationFailure::before_effect_with_cause(
                    error,
                    ModelChangeCause::Interrupted,
                )
            })?;
        let observed = self
            .inner
            .lifecycle
            .run_control_observed(
                permit,
                attached.session.set_model(
                    permit.provider_generation(),
                    change.clone(),
                    target.capabilities().clone(),
                ),
            )
            .await;
        let effect = match observed {
            Ok(effect) => effect,
            Err(failure) if failure.stage() == ProviderOperationStage::BeforeEffect => {
                return Err(failure);
            }
            Err(failure) => {
                self.inner
                    .lifecycle
                    .record_control_state(permit, &ProviderSessionState::CleanupRequired);
                let cause = failure
                    .model_change_cause()
                    .unwrap_or_else(|| match failure.error() {
                        AgentError::Provider { .. } | AgentError::Deadline => {
                            ModelChangeCause::ProviderAnswer
                        }
                        AgentError::AuditFailure => ModelChangeCause::Audit,
                        _ => ModelChangeCause::Interrupted,
                    });
                let failure = failure.fenced().with_model_change_cause(cause);
                return Err(failure);
            }
        };
        let verified = (|| {
            if effect.identity() != change.after() || effect.capabilities() != target.capabilities()
            {
                return Err((
                    ModelChangeCause::ProviderAnswer,
                    AgentError::Protocol("model control acknowledged another configuration".into()),
                ));
            }
            if let Some(initiation) = &active_initiation {
                super::agent::checked_tools_unsupported(initiation, effect.approval_mode())
                    .map_err(|error| (ModelChangeCause::ToolsUnsupported, error))?;
            }
            if effect.effort_level().is_some_and(|level| {
                !target
                    .capabilities()
                    .effort_levels()
                    .and_then(|levels| {
                        levels.restricted_to(self.operation_capabilities().effort_levels())
                    })
                    .is_some_and(|levels| levels.contains(level))
            }) {
                return Err((
                    ModelChangeCause::ProviderAnswer,
                    AgentError::Protocol(
                        "model control acknowledged an effort outside model capabilities".into(),
                    ),
                ));
            }
            effect
                .configuration()
                .configured_provider(target.as_ref(), self.inner.traces.clone())
                .map_err(|error| (ModelChangeCause::ProviderAnswer, error))
        })();
        let normalized = match verified {
            Ok(provider) => provider,
            Err((cause, error)) => {
                self.inner
                    .lifecycle
                    .record_control_state(permit, &ProviderSessionState::CleanupRequired);
                return Err(ProviderOperationFailure::new(
                    error,
                    ProviderSessionState::CleanupRequired,
                )
                .with_model_change_cause(cause));
            }
        };
        self.acknowledge_configuration(
            permit,
            control,
            effect.identity().clone(),
            effect.configuration(),
        )
        .await?;
        if let Err(error) = self
            .inner
            .manager
            .record_model_change(change, effect.configuration(), effect.timing(), actor)
            .await
        {
            self.inner
                .lifecycle
                .record_control_state(permit, &ProviderSessionState::CleanupRequired);
            return Err(ProviderOperationFailure::new(
                AgentError::Storage(error),
                ProviderSessionState::CleanupRequired,
            )
            .with_model_change_cause(ModelChangeCause::Persistence));
        }
        match effect.timing() {
            ModelChangeTiming::NextTurn => {}
            ModelChangeTiming::SubsequentResponses => self
                .inner
                .lifecycle
                .acknowledge_active_configuration(normalized.clone()),
        }
        *self.inner.provider.write().expect("current model binding") = normalized;
        Ok(effect)
    }
}

async fn supervise_control<T>(
    operation: impl Future<Output = ProviderOperationResult<T>>,
    panicked: impl Fn() -> ProviderOperationFailure,
) -> ProviderOperationResult<T> {
    let mut operation = Box::pin(operation);
    let mut result = poll_fn(|context| {
        match catch_unwind(AssertUnwindSafe(|| operation.as_mut().poll(context))) {
            Ok(poll) => poll,
            Err(payload) => {
                std::mem::forget(payload);
                // Fence before cleaning up the faulted future's captures.
                Poll::Ready(Err(panicked()))
            }
        }
    })
    .await;
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(operation))) {
        std::mem::forget(payload);
        let failure = panicked();
        // Preserve any already-returned primary failure and its cause when
        // cleanup also panics; either way this generation is now uncertain.
        result = Err(match result {
            Err(primary) => {
                let cause = primary.model_change_cause();
                let fenced = ProviderOperationFailure::new(
                    primary.into_error(),
                    ProviderSessionState::CleanupRequired,
                );
                match cause {
                    Some(cause) => fenced.with_model_change_cause(cause),
                    None => fenced,
                }
            }
            Ok(_) => failure,
        });
    }
    result
}

#[cfg(test)]
#[path = "../../../../tests/application/agent_execution/agents/models/control_cleanup.rs"]
mod control_cleanup;
