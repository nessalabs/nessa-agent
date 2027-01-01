//! Agent-facing calls into the single attachment lifecycle owner.
use super::lifecycle::{CloseAttempt, WorkPermit};
use super::{Agent, AgentError};
use crate::agent_execution::providers::{
    ProviderOperationFailure, ProviderSessionState, SessionCloseRequest,
};
use crate::agent_execution::tools::ToolReviewInput;
use nessa_agent_domain::agent_execution::permissions::PermissionRequest;
use std::{future::Future, sync::Arc};

pub(super) type AcceptedControl = Arc<WorkPermit>;
impl Agent {
    pub(super) fn start_shutdown(&self, request: SessionCloseRequest) -> CloseAttempt {
        self.inner.lifecycle.start_stop(request)
    }
    pub(super) fn start_shutdown_naming_fence(&self, request: SessionCloseRequest) -> CloseAttempt {
        self.inner.lifecycle.start_stop_naming_fence(request)
    }
    pub(super) fn accept_control(&self) -> Result<AcceptedControl, AgentError> {
        self.inner.lifecycle.accept_control().map(Arc::new)
    }
    pub(super) async fn run_control<T>(
        &self,
        admission: AcceptedControl,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, AgentError> {
        self.inner
            .lifecycle
            .run_control(&admission, operation)
            .await
    }
    pub(super) async fn run_control_observed<T>(
        &self,
        admission: AcceptedControl,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, ProviderOperationFailure> {
        self.inner
            .lifecycle
            .run_control_observed(&admission, operation)
            .await
    }
    pub(super) async fn validate_permission_receipt(
        &self,
        admission: &WorkPermit,
        request: &PermissionRequest,
        input: &ToolReviewInput,
    ) -> Result<(), AgentError> {
        let result = self
            .inner
            .manager
            .validate_permission_evidence(request, input)
            .await;
        if result.is_err() {
            self.inner
                .lifecycle
                .record_control_state(admission, &ProviderSessionState::CleanupRequired);
        }
        result
    }
    pub(super) async fn validate_and_record_permission_answer(
        &self,
        admission: &WorkPermit,
        resolution: &nessa_agent_ports::agent_execution::permissions::PermissionResolution,
    ) -> Result<(), AgentError> {
        self.validate_permission_receipt(admission, resolution.request(), resolution.input())
            .await?;
        if let Some(answered) = self
            .inner
            .manager
            .record_permission_answered(resolution)
            .await
        {
            self.publish(answered);
        }
        Ok(())
    }
    pub(super) fn accept_preparation(&self) -> Result<AcceptedControl, AgentError> {
        self.inner.lifecycle.accept_preparation().map(Arc::new)
    }
    pub(super) async fn run_preparation<T>(
        &self,
        admission: AcceptedControl,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, AgentError> {
        self.inner
            .lifecycle
            .run_preparation(&admission, operation)
            .await
    }
    pub(super) fn stop_control_admission(&self) {
        self.inner
            .lifecycle
            .block(self.inner.lifecycle.work_generation());
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/agents/coordination.rs"]
mod tests;
