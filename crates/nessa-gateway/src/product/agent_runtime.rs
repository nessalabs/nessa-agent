use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_protocol::product::generated::{
    AgentRuntimeGeneration, AgentRuntimeInvalidReason, AgentRuntimeState, AgentRuntimeStatus,
    AgentsRecheckRuntimesParams, AgentsRecheckRuntimesResult, AgentsRuntimeStatusResult,
    AgentsSetExecutablePathParams, MAX_EXECUTABLE_PATH_BYTES, MAX_RUNTIME_REQUEST_ID_BYTES,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::runtimes::{self, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use serde_json::json;

pub(super) fn runtime_status(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    if frame.params != json!({}) {
        return failure(&frame.id, "invalid_request");
    }
    let wire = state.agents.gateway_catalog.wire();
    success(
        &frame.id,
        &AgentsRuntimeStatusResult {
            agents: state
                .agents
                .runtimes
                .0
                .statuses()
                .iter()
                .map(wire_status)
                .collect(),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        },
    )
}

pub(super) fn recheck_runtimes(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsRecheckRuntimesParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    if !request_id_fits(&params.request_id) {
        return failure(&frame.id, "invalid_request");
    }
    let agent = match params.agent.as_deref().map(AgentId::parse) {
        None => None,
        Some(Some(agent)) => Some(agent),
        Some(None) => return failure(&frame.id, "invalid_request"),
    };
    match state.agents.runtimes.0.recheck(agent) {
        Ok(generations) => success(
            &frame.id,
            &AgentsRecheckRuntimesResult {
                generations: generations
                    .into_iter()
                    .map(|(agent, generation)| AgentRuntimeGeneration {
                        agent: agent.name().into(),
                        generation,
                    })
                    .collect(),
                gateway_epoch: state.agents.gateway_catalog.wire().gateway_epoch,
            },
        ),
        Err(refusal) => failure(&frame.id, refusal.code()),
    }
}

pub(super) fn set_executable_path(frame: RequestFrame) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsSetExecutablePathParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let path_fits = params.path.as_ref().is_none_or(|path| {
        !path.is_empty() && path.len() <= MAX_EXECUTABLE_PATH_BYTES && path.starts_with('/')
    });
    if !request_id_fits(&params.request_id) || !path_fits || AgentId::parse(&params.agent).is_none()
    {
        return failure(&frame.id, "invalid_request");
    }
    failure(&frame.id, "temporarily_unavailable")
}

fn request_id_fits(request_id: &str) -> bool {
    !request_id.is_empty() && request_id.len() <= MAX_RUNTIME_REQUEST_ID_BYTES
}

pub(super) fn wire_status(status: &runtimes::AgentRuntimeStatus) -> AgentRuntimeStatus {
    AgentRuntimeStatus {
        agent: status.agent.name().into(),
        state: wire_state(status.state),
        provisional: status.provisional,
        pinned: status.pinned,
        path: status.path.clone(),
        version: status.version.clone(),
        required: status.required.clone(),
        newer_path: status.newer_path.clone(),
        invalid_reason: status.invalid_reason.map(wire_reason),
        install_command: status.install_command.clone(),
        update_command: status.update_command.clone(),
        generation: status.generation,
    }
}

fn wire_state(state: RuntimeState) -> AgentRuntimeState {
    match state {
        RuntimeState::Resolving => AgentRuntimeState::Resolving,
        RuntimeState::Ready => AgentRuntimeState::Ready,
        RuntimeState::Missing => AgentRuntimeState::Missing,
        RuntimeState::Unresolved => AgentRuntimeState::Unresolved,
        RuntimeState::Outdated => AgentRuntimeState::Outdated,
        RuntimeState::Blocked => AgentRuntimeState::Blocked,
        RuntimeState::Shadowed => AgentRuntimeState::Shadowed,
        RuntimeState::Invalid => AgentRuntimeState::Invalid,
        RuntimeState::Managed => AgentRuntimeState::Managed,
    }
}

fn wire_reason(reason: InvalidReason) -> AgentRuntimeInvalidReason {
    match reason {
        InvalidReason::PinnedMissing => AgentRuntimeInvalidReason::PinnedMissing,
        InvalidReason::NotRegularFile => AgentRuntimeInvalidReason::NotRegularFile,
        InvalidReason::NotExecutable => AgentRuntimeInvalidReason::NotExecutable,
        InvalidReason::UnsafeFolder => AgentRuntimeInvalidReason::UnsafeFolder,
        InvalidReason::TemporaryFolder => AgentRuntimeInvalidReason::TemporaryFolder,
        InvalidReason::UnsupportedShim => AgentRuntimeInvalidReason::UnsupportedShim,
        InvalidReason::VersionUnreadable => AgentRuntimeInvalidReason::VersionUnreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_word_is_the_one_the_wire_carries() {
        for state in RuntimeState::ALL {
            assert_eq!(wire_state(state).as_str(), state.as_str());
        }
        for reason in [
            InvalidReason::PinnedMissing,
            InvalidReason::NotRegularFile,
            InvalidReason::NotExecutable,
            InvalidReason::UnsafeFolder,
            InvalidReason::TemporaryFolder,
            InvalidReason::UnsupportedShim,
            InvalidReason::VersionUnreadable,
        ] {
            assert_eq!(wire_reason(reason).as_str(), reason.as_str());
        }
    }
}
