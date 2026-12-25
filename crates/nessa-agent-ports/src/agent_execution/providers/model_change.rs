//! Provider-issued authority and acknowledged configuration for model changes.
#![deny(missing_docs)]

use crate::agent_execution::{permissions::ActionContext, traces::LocalTraceStore};
use std::{fmt, sync::Arc};

use super::{AgentProvider, ApprovalMode, ProviderIdentity, ProviderOperationFailure};
use crate::agent_execution::agents::AgentError;
use nessa_agent_domain::{
    effective_capabilities::value_objects::EffectiveCapabilities,
    model_metadata::value_objects::EffortLevel,
};

/// Typed reason a live model change did not complete or was refused.
///
/// Carried on [`super::ProviderOperationFailure::model_change_cause`] and
/// [`ModelChangeRefusal::cause`] independently of diagnostic error text and
/// [`super::ProviderOperationStage`]. Consumers combine this cause with the
/// operation stage to decide whether to fall back to a session handoff,
/// recover, or report a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelChangeCause {
    /// The provider or binding does not offer live model changes.
    ///
    /// Set by [`ModelChange::between`] when the prior provider exposes no model
    /// change context, or by an adapter before sending when its profile refuses
    /// live model changes as unsupported. Always
    /// [`super::ProviderOperationStage::BeforeEffect`].
    LiveChangeUnsupported,
    /// The provider adapter refused the change locally before writing any
    /// native control to the transport.
    ///
    /// Set by an adapter when local pre-send validation declines the target
    /// model without touching the provider session. Always
    /// [`super::ProviderOperationStage::BeforeEffect`].
    ProviderDeclined,
    /// The provider answered with an error, timed out, or returned an
    /// unverified or incompatible configuration after the native control was
    /// sent.
    ///
    /// Set by the provider adapter on post-send RPC error or timeout, or by
    /// `Settings::use_provider` when post-acknowledgement verification rejects the
    /// returned identity, capabilities, effort level, or normalized provider.
    /// Always [`super::ProviderOperationStage::EffectUncertain`].
    ProviderAnswer,
    /// Recording required configuration-control or interleaved turn audit evidence failed.
    ///
    /// Set by `Settings::use_provider` either before sending (when the initial
    /// `Requested` audit fails, [`super::ProviderOperationStage::BeforeEffect`])
    /// or after native entry (when `Acknowledged` or final `Applied`, `Failed`,
    /// or `Refused` audit fails,
    /// [`super::ProviderOperationStage::EffectUncertain`]).
    Audit,
    /// Admitted work has not yet started executing on the native session.
    ///
    /// Set by `Settings::use_provider` before sending when queued, selected, or
    /// preparing work is present. Always
    /// [`super::ProviderOperationStage::BeforeEffect`].
    UnstartedWork,
    /// The prior and target provider factories do not form a valid
    /// same-provider model transition.
    ///
    /// Set by [`ModelChange::between`] when factories disagree on provider
    /// name, model metadata, hook policy, target configuration normalization,
    /// or select the same model. Always
    /// [`super::ProviderOperationStage::BeforeEffect`].
    InvalidConfiguration,
    /// The prior and target factories target different execution contexts or
    /// harness hosts.
    ///
    /// Set by [`ModelChange::between`] when the harness host identity or model
    /// change context differs between prior and target. Always
    /// [`super::ProviderOperationStage::BeforeEffect`].
    OtherContext,
    /// The target or acknowledged approval mode is incompatible with the
    /// active invocation's tool requirements.
    ///
    /// Set by `Settings::use_provider` before sending when the target mode is
    /// incompatible ([`super::ProviderOperationStage::BeforeEffect`]), or after
    /// acknowledgement if the provider stepped to an incompatible mode
    /// ([`super::ProviderOperationStage::EffectUncertain`]).
    ToolsUnsupported,
    /// Persisting the acknowledged model change to durable session storage
    /// failed after the provider acknowledged it.
    ///
    /// Set by `Settings::use_provider` when durable session storage rejects the
    /// model-change record. Always
    /// [`super::ProviderOperationStage::EffectUncertain`].
    Persistence,
    /// The model-change control was interrupted by session close, channel
    /// drop, stale evidence, an interleaved turn failure, or task panic.
    ///
    /// Set by `Settings::use_provider` or the provider adapter when lifecycle
    /// admission refuses an unavailable or closed session
    /// ([`super::ProviderOperationStage::BeforeEffect`]), or when a running
    /// control is interrupted, closed, or panics
    /// ([`super::ProviderOperationStage::EffectUncertain`]).
    Interrupted,
}

/// Typed pre-send refusal returned by [`ModelChange::between`].
///
/// Separates the machine-readable [`ModelChangeCause`] from the bounded
/// diagnostic [`AgentError`] so callers never parse error text to distinguish
/// an unsupported live change from a configuration or context mismatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChangeRefusal {
    cause: ModelChangeCause,
    error: AgentError,
}

impl ModelChangeRefusal {
    /// Pair a pre-send [`ModelChangeCause`] with its bounded diagnostic `error`.
    pub fn new(cause: ModelChangeCause, error: AgentError) -> Self {
        Self {
            cause,
            error: error.bounded(),
        }
    }

    /// Machine-readable reason the transition was refused before any provider
    /// control ran.
    pub fn cause(&self) -> ModelChangeCause {
        self.cause
    }

    /// Bounded diagnostic detail describing why the transition was refused.
    pub fn error(&self) -> &AgentError {
        &self.error
    }

    /// Consume the refusal and return `(cause, error)`.
    pub fn into_parts(self) -> (ModelChangeCause, AgentError) {
        (self.cause, self.error)
    }

    /// Consume the refusal and return its diagnostic [`AgentError`].
    pub fn into_error(self) -> AgentError {
        self.error
    }
}

impl fmt::Display for ModelChangeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl std::error::Error for ModelChangeRefusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

#[derive(Clone, Debug)]
pub(super) struct ModelControl(Arc<u64>);

impl PartialEq for ModelControl {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for ModelControl {}

/// An exact same-provider transition whose factories agree on execution context.
/// `between` checks live host ownership separately from saved configuration facts;
/// the host identity is borrowed for validation and is not retained in this record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChange {
    control: Option<ModelControl>,
    served_model_id: Option<String>,
    before: ProviderIdentity,
    after: ProviderIdentity,
    context: String,
    prior_configuration: ModelConfiguration,
    requested_configuration: ModelConfiguration,
}
impl ModelChange {
    /// Compare provider-owned context proofs without opening either provider.
    ///
    /// Performs only pure, synchronous local checks against `prior` and
    /// `target`; it acquires no resources and performs no I/O.
    ///
    /// # Errors
    /// Returns [`ModelChangeRefusal`] with one of three pre-send causes:
    /// - [`ModelChangeCause::LiveChangeUnsupported`] when `prior` exposes no
    ///   model change context.
    /// - [`ModelChangeCause::OtherContext`] when `prior` and `target` disagree
    ///   on harness host ownership or execution context.
    /// - [`ModelChangeCause::InvalidConfiguration`] when the factories
    ///   disagree on provider name, model metadata, hook policy, select the
    ///   same model, carry an invalid context string, or fail target
    ///   configuration normalization.
    pub fn between(
        prior: &dyn AgentProvider,
        target: &dyn AgentProvider,
    ) -> Result<Self, ModelChangeRefusal> {
        let before = prior.identity();
        let after = target.identity();
        if before.model_id() != prior.capabilities().model().model_id()
            || after.model_id() != target.capabilities().model().model_id()
            || prior.native_hooks_allowed() != target.native_hooks_allowed()
        {
            return Err(ModelChangeRefusal::new(
                ModelChangeCause::InvalidConfiguration,
                AgentError::Configuration(
                    "model change has inconsistent model or hook configuration".into(),
                ),
            ));
        }
        if prior.harness_host_identity() != target.harness_host_identity() {
            return Err(ModelChangeRefusal::new(
                ModelChangeCause::OtherContext,
                AgentError::Configuration("model change selects another harness host".into()),
            ));
        }
        let context = prior.model_change_context().ok_or_else(|| {
            ModelChangeRefusal::new(
                ModelChangeCause::LiveChangeUnsupported,
                AgentError::Unsupported("model change".into()),
            )
        })?;
        if target.model_change_context().as_ref() != Some(&context) {
            return Err(ModelChangeRefusal::new(
                ModelChangeCause::OtherContext,
                AgentError::Configuration("model change selects another execution context".into()),
            ));
        }
        let requested_configuration =
            ModelConfiguration::new(target.approval_mode(), target.effort_level());
        requested_configuration
            .configured_provider(target, target.traces())
            .map_err(|error| {
                ModelChangeRefusal::new(ModelChangeCause::InvalidConfiguration, error)
            })?;
        Self::restore(
            before,
            after,
            context,
            ModelConfiguration::new(prior.approval_mode(), prior.effort_level()),
            requested_configuration,
        )
        .map_err(|error| ModelChangeRefusal::new(ModelChangeCause::InvalidConfiguration, error))
    }
    #[doc(hidden)]
    pub fn restore(
        before: ProviderIdentity,
        after: ProviderIdentity,
        context: String,
        prior_configuration: ModelConfiguration,
        requested_configuration: ModelConfiguration,
    ) -> Result<Self, AgentError> {
        if before.name() != after.name()
            || before.model_id() == after.model_id()
            || context.is_empty()
            || context.len() > ProviderIdentity::MAX_CONTEXT_BYTES
            || context.chars().any(char::is_control)
        {
            return Err(AgentError::Configuration(
                "invalid same-provider model transition".into(),
            ));
        }
        Ok(Self {
            control: None,
            served_model_id: None,
            before,
            after,
            context,
            prior_configuration,
            requested_configuration,
        })
    }
    pub(super) fn for_dispatch(
        mut self,
        generation: u64,
        served_model_id: Option<String>,
    ) -> (Self, ModelControl) {
        let control = ModelControl(Arc::new(generation));
        self.control = Some(control.clone());
        self.served_model_id = served_model_id;
        (self, control)
    }
    /// Refuse the live request received by the backend before writing to the provider.
    ///
    /// Pass the local diagnostic as `error`. An unsupported operation reports
    /// [`ModelChangeCause::LiveChangeUnsupported`], other refusals report
    /// [`ModelChangeCause::ProviderDeclined`]. The session accepts this proof
    /// only for the dispatch that supplied this change. After attempting a
    /// write, return [`ProviderOperationFailure::new`] instead.
    pub fn declined_before_send(&self, error: AgentError) -> ProviderOperationFailure {
        ProviderOperationFailure::model_declined(error, self.control.clone())
    }
    /// Exact identity whose saved selection this transition replaces.
    pub fn before(&self) -> &ProviderIdentity {
        &self.before
    }
    /// Exact identity selected after this transition.
    pub fn after(&self) -> &ProviderIdentity {
        &self.after
    }
    /// Target provider-served wire model identifier when it differs from
    /// [`Self::after`]'s catalog model ID.
    pub fn served_model_id(&self) -> Option<&str> {
        self.served_model_id.as_deref()
    }
    /// Owner-observed native settings before this model transition.
    pub fn prior_configuration(&self) -> &ModelConfiguration {
        &self.prior_configuration
    }
    /// Validated target factory settings for an unattached model selection.
    /// A live native acknowledgement may legitimately adjust them.
    pub fn requested_configuration(&self) -> &ModelConfiguration {
        &self.requested_configuration
    }
    #[doc(hidden)]
    pub fn context(&self) -> &str {
        &self.context
    }
}

/// Native boundary at which an acknowledged model choice can affect work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelChangeTiming {
    /// The streaming provider applies the choice to subsequent responses.
    SubsequentResponses,
    /// The current native turn retains its captured configuration.
    NextTurn,
}

/// One verified provider configuration, including native adjustments to effort or mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChangeEffect {
    identity: ProviderIdentity,
    capabilities: EffectiveCapabilities,
    approval_mode: Option<ApprovalMode>,
    effort_level: Option<EffortLevel>,
    timing: ModelChangeTiming,
}
impl ModelChangeEffect {
    /// Construct the complete configuration verified by a provider control response.
    pub fn new(
        identity: ProviderIdentity,
        capabilities: EffectiveCapabilities,
        approval_mode: Option<ApprovalMode>,
        effort_level: Option<EffortLevel>,
        timing: ModelChangeTiming,
    ) -> Self {
        Self {
            identity,
            capabilities,
            approval_mode,
            effort_level,
            timing,
        }
    }
    /// Exact acknowledged provider/model/context identity.
    pub fn identity(&self) -> &ProviderIdentity {
        &self.identity
    }
    /// Model limits and features governing subsequent admission.
    pub fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    /// Provider preset after any model-induced native adjustment.
    pub fn approval_mode(&self) -> Option<ApprovalMode> {
        self.approval_mode
    }
    /// Reasoning effort after any model-induced native adjustment.
    pub fn effort_level(&self) -> Option<&EffortLevel> {
        self.effort_level.as_ref()
    }
    /// Native application boundary; it does not relabel an existing turn.
    pub fn timing(&self) -> ModelChangeTiming {
        self.timing
    }
}

/// Durable native mode and effort; catalogue capabilities remain factory-owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelConfiguration {
    approval_mode: Option<ApprovalMode>,
    effort_level: Option<EffortLevel>,
}
impl ModelConfiguration {
    /// Retain the complete native settings acknowledged by a configuration control.
    pub fn new(approval_mode: Option<ApprovalMode>, effort_level: Option<EffortLevel>) -> Self {
        Self {
            approval_mode,
            effort_level,
        }
    }
    #[doc(hidden)]
    pub fn configured_provider(
        &self,
        provider: &dyn AgentProvider,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        let normalized = provider.with_model_configuration(
            self.approval_mode(),
            self.effort_level().cloned(),
            traces,
        )?;
        if normalized.identity() != provider.identity()
            || normalized.capabilities() != provider.capabilities()
            || normalized.native_hooks_allowed() != provider.native_hooks_allowed()
            || normalized.approval_mode() != self.approval_mode()
            || normalized.effort_level().as_ref() != self.effort_level()
            || normalized.model_change_context() != provider.model_change_context()
            || normalized.served_model_id() != provider.served_model_id()
            || normalized.harness_host_identity() != provider.harness_host_identity()
        {
            return Err(AgentError::Protocol(
                "configuration normalization changed binding or ignored settings".into(),
            ));
        }
        Ok(normalized)
    }
    /// Native preset after this configuration control.
    pub fn approval_mode(&self) -> Option<ApprovalMode> {
        self.approval_mode
    }
    /// Native reasoning effort after this configuration control.
    pub fn effort_level(&self) -> Option<&EffortLevel> {
        self.effort_level.as_ref()
    }
}
impl ModelChangeEffect {
    /// Durable settings accompanying this acknowledged model identity.
    pub fn configuration(&self) -> ModelConfiguration {
        ModelConfiguration::new(self.approval_mode, self.effort_level.clone())
    }
}

/// One saved, attributed model transition and its complete native acknowledgement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelChangeRecord {
    change: ModelChange,
    actor: ActionContext,
    configuration: ModelConfiguration,
    timing: Option<ModelChangeTiming>,
}
impl ModelChangeRecord {
    #[doc(hidden)]
    pub fn new(
        change: ModelChange,
        actor: ActionContext,
        configuration: ModelConfiguration,
        timing: Option<ModelChangeTiming>,
    ) -> Self {
        Self {
            change,
            actor,
            configuration,
            timing,
        }
    }
    pub(crate) fn retained_payload_bytes(&self) -> usize {
        let identity = |value: &ProviderIdentity| {
            value
                .name()
                .len()
                .saturating_add(value.model_id().len())
                .saturating_add(value.context().len())
        };
        identity(self.change.before())
            .saturating_add(identity(self.change.after()))
            .saturating_add(self.change.context.len())
            .saturating_add(
                self.change
                    .prior_configuration
                    .effort_level()
                    .map_or(0, |level| level.as_str().len()),
            )
            .saturating_add(
                self.change
                    .requested_configuration
                    .effort_level()
                    .map_or(0, |level| level.as_str().len()),
            )
            .saturating_add(self.actor.principal_id().len())
            .saturating_add(self.actor.surface_id().len())
            .saturating_add(self.actor.request_id().len())
            .saturating_add(
                self.configuration
                    .effort_level()
                    .map_or(0, |level| level.as_str().len()),
            )
    }
    /// Exact before/after provider identities authorized by this operation.
    pub fn change(&self) -> &ModelChange {
        &self.change
    }
    /// Host-verified actor, surface and original request identity.
    pub fn actor(&self) -> &ActionContext {
        &self.actor
    }
    /// Native application boundary; absent for an unattached deferred choice.
    pub fn timing(&self) -> Option<ModelChangeTiming> {
        self.timing
    }
    /// Native settings acknowledged with this transition.
    pub fn configuration(&self) -> &ModelConfiguration {
        &self.configuration
    }
}

/// The native setting changed by one attributed control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionConfigurationKind {
    /// A model change and all settings adjusted with it.
    Model,
    /// An explicit provider approval preset.
    ApprovalMode,
    /// An explicit reasoning effort level.
    EffortLevel,
}
/// The last durable configuration control, distinct from historical model identity changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionConfigurationRecord {
    before: Option<ModelConfiguration>,
    after: ModelConfiguration,
    actor: ActionContext,
    kind: SessionConfigurationKind,
}
impl SessionConfigurationRecord {
    #[doc(hidden)]
    pub fn new(
        before: Option<ModelConfiguration>,
        after: ModelConfiguration,
        actor: ActionContext,
        kind: SessionConfigurationKind,
    ) -> Self {
        Self {
            before,
            after,
            actor,
            kind,
        }
    }
    /// Last acknowledged settings before this control, if previously recorded.
    pub fn before(&self) -> Option<&ModelConfiguration> {
        self.before.as_ref()
    }
    /// Complete settings after this control.
    pub fn after(&self) -> &ModelConfiguration {
        &self.after
    }
    /// Original host-verified action identity.
    pub fn actor(&self) -> &ActionContext {
        &self.actor
    }
    /// Which native control established these settings.
    pub fn kind(&self) -> SessionConfigurationKind {
        self.kind
    }
    pub(crate) fn validate_relationship(
        &self,
        model: Option<&ModelChangeRecord>,
    ) -> Result<(), AgentError> {
        let valid = self.before().is_some_and(|before| match self.kind() {
            SessionConfigurationKind::ApprovalMode => {
                before.effort_level() == self.after().effort_level()
            }
            SessionConfigurationKind::EffortLevel => {
                before.approval_mode() == self.after().approval_mode()
            }
            SessionConfigurationKind::Model => model.is_some_and(|model| {
                before == model.change().prior_configuration()
                    && self.after() == model.configuration()
                    && self.actor() == model.actor()
            }),
        });
        if !valid {
            return Err(AgentError::Protocol(
                "configuration kind disagrees with retained settings or model".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn retained_payload_bytes(&self) -> usize {
        self.before
            .as_ref()
            .and_then(|configuration| configuration.effort_level())
            .map_or(0, |level| level.as_str().len())
            .saturating_add(
                self.after
                    .effort_level()
                    .map_or(0, |level| level.as_str().len()),
            )
            .saturating_add(self.actor.principal_id().len())
            .saturating_add(self.actor.surface_id().len())
            .saturating_add(self.actor.request_id().len())
    }
}
