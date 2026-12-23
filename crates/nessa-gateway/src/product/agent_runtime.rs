use super::socket::{failure, failure_with_details, success, LaunchSourceCaller};
use super::state::ProductRouteState;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_machines::{
    limits::MAX_RUNTIME_REQUEST_ID_BYTES,
    shapes::{
        AgentExecutableInvalidDetails, AgentRuntimeCommandErrorCode as Code,
        AgentRuntimeGeneration, AgentRuntimeInvalidReason, AgentRuntimeNote, AgentRuntimeNoteKind,
        AgentRuntimeRateLimitedDetails, AgentRuntimeState, AgentRuntimeStatus,
        AgentsRecheckRuntimesParams, AgentsRecheckRuntimesResult, AgentsRuntimeStatusResult,
        AgentsSetEnabledParams, AgentsSetEnabledResult, AgentsSetExecutablePathParams,
        AgentsSetExecutablePathResult,
    },
};
use nessa_gateway_machines::agents::application::{
    pin_executable, CommandInitiator, EnablementCommand, EnablementRefusal, ExecutablePin,
    LaunchSourceChange, LaunchSourceSetting, PinRefusal, PinStoreFailure, RecheckRefusal,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::agents::runtimes::{self, InvalidReason, RuntimeState};
use nessa_types::agents::AgentId;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

pub(super) fn runtime_status(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    if frame.params != json!({}) {
        return failure(&frame.id, "invalid_request");
    }
    state.agent_readiness.refresh();
    if let Some(sign_ins) = &state.agents.standard_sign_ins {
        sign_ins.status_read();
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

pub(super) async fn recheck_runtimes(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if frame
        .params
        .get("agent")
        .is_some_and(serde_json::Value::is_null)
    {
        return failure(&frame.id, "invalid_request");
    }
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
    let runtimes = state.agents.runtimes.0.clone();
    let rechecks = state.agents.rechecks.clone();
    let principal = session.context().principal_id().as_str().to_owned();
    let request_id = params.request_id;
    let answered = nessa_telemetry::blocking(move || {
        rechecks.recheck(
            runtimes.as_ref(),
            &principal,
            &request_id,
            agent,
            nessa_timer::clock::now(),
        )
    })
    .await;
    match answered {
        Ok(Ok(generations)) => success(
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
        Ok(Err(RecheckRefusal::RateLimited(wait))) => refused(
            &frame.id,
            Code::RateLimited,
            &AgentRuntimeRateLimitedDetails {
                retry_after_ms: whole_milliseconds(wait),
            },
        ),
        Ok(Err(RecheckRefusal::Managed)) => failure(&frame.id, Code::AgentRuntimeManaged.as_str()),
        Ok(Err(RecheckRefusal::RequestReused)) => failure(&frame.id, Code::RequestReused.as_str()),
        Ok(Err(RecheckRefusal::Unavailable)) | Err(_) => {
            failure(&frame.id, Code::TemporarilyUnavailable.as_str())
        }
    }
}

fn whole_milliseconds(wait: Duration) -> u64 {
    u64::try_from(wait.as_nanos().div_ceil(1_000_000))
        .unwrap_or(u64::MAX)
        .max(1)
}

pub(super) async fn set_executable_path(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsSetExecutablePathParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let pin = params
        .path
        .as_deref()
        .map(|path| ExecutablePin::new(Path::new(path)));
    let path_fits = pin.as_ref().is_none_or(Option::is_some);
    let pin = pin.flatten();
    let agent = AgentId::parse(&params.agent);
    let (true, true, Some(agent)) = (request_id_fits(&params.request_id), path_fits, agent) else {
        return failure(&frame.id, "invalid_request");
    };
    let catalog_launch = state
        .agents
        .gateway_catalog
        .current()
        .agents()
        .described(agent)
        .is_some_and(|entry| entry.standard().is_some());
    if catalog_launch && params.path.is_some() {
        return failure(&frame.id, "invalid_request");
    }
    let runtimes = state.agents.runtimes.0.clone();
    let Some(sources) = state.agents.launch_sources.clone() else {
        let code = if runtimes.status(agent).state == RuntimeState::Managed {
            Code::AgentRuntimeManaged
        } else {
            Code::ConversationsNotConfigured
        };
        return failure(&frame.id, code.as_str());
    };
    let caller = LaunchSourceCaller::of(state, session);
    let asked = params.path;
    let request_id = params.request_id;
    let catalog = state.agents.gateway_catalog.clone();
    let answered = nessa_telemetry::blocking(move || {
        let change = |pin| LaunchSourceChange {
            agent,
            setting: LaunchSourceSetting::Pin(pin),
            asked: asked.clone(),
            request_id: request_id.clone(),
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            surface_id: caller.surface_id.clone(),
            caller_kind: caller.caller_kind.clone(),
        };
        pin_executable(
            runtimes.as_ref(),
            sources.as_ref(),
            agent,
            pin.as_ref(),
            change,
        )
        .map(|status| (status, catalog.wire()))
    })
    .await;
    match answered {
        Ok(Ok((status, wire))) => success(
            &frame.id,
            &AgentsSetExecutablePathResult {
                status: wire_status(&status),
                snapshot_id: wire.snapshot_id,
                gateway_epoch: wire.gateway_epoch,
            },
        ),
        Ok(Err(PinRefusal::Invalid(reason))) => refused(
            &frame.id,
            Code::AgentExecutableInvalid,
            &AgentExecutableInvalidDetails {
                reason: wire_reason(reason),
            },
        ),
        Ok(Err(refusal)) => failure(&frame.id, pin_code(refusal).as_str()),
        Err(_) => failure(&frame.id, Code::TemporarilyUnavailable.as_str()),
    }
}

pub(super) async fn set_enabled(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<AgentsSetEnabledParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let (true, Some(agent), true) = (
        request_id_fits(&params.request_id),
        AgentId::parse(&params.agent),
        match (params.enabled, params.launch_digest.as_deref()) {
            (true, Some(digest)) => digest_fits(digest),
            (true, None) => false,
            (false, digest) => digest.is_none_or(digest_fits),
        },
    ) else {
        return failure(&frame.id, "invalid_request");
    };
    let launch_digest = params.launch_digest.filter(|_| params.enabled);
    let Some(enablements) = state.agents.enablements.clone() else {
        return failure(&frame.id, Code::ConversationsNotConfigured.as_str());
    };
    let caller = LaunchSourceCaller::of(state, session);
    let command = EnablementCommand {
        agent,
        enabled: params.enabled,
        launch_digest,
        gateway_epoch: state.agents.gateway_catalog.wire().gateway_epoch,
        request_id: params.request_id,
        initiator: CommandInitiator {
            organization_id: caller.organization_id,
            principal_id: caller.principal_id,
            surface_id: caller.surface_id,
            caller_kind: caller.caller_kind,
        },
    };
    let answered = nessa_telemetry::blocking(move || enablements.set(&command)).await;
    let code = match answered {
        Ok(Ok(outcome)) => {
            return success(
                &frame.id,
                &AgentsSetEnabledResult {
                    agent: outcome.agent.name().into(),
                    enabled: outcome.enabled,
                    snapshot_id: outcome.snapshot,
                    gateway_epoch: outcome.gateway_epoch,
                },
            )
        }
        Ok(Err(EnablementRefusal::NotCatalogAgent)) => Code::NotACatalogAgent,
        Ok(Err(EnablementRefusal::LaunchChanged)) => Code::LaunchChanged,
        Ok(Err(EnablementRefusal::RequestReused)) => Code::RequestReused,
        Ok(Err(EnablementRefusal::Storage)) => Code::AgentRuntimeStorageFailed,
        Ok(Err(EnablementRefusal::Audit)) => Code::AgentRuntimeAuditFailed,
        Ok(Err(EnablementRefusal::Unavailable)) | Err(_) => Code::TemporarilyUnavailable,
    };
    failure(&frame.id, code.as_str())
}

fn pin_code(refusal: PinRefusal) -> Code {
    match refusal {
        PinRefusal::Invalid(_) => Code::AgentExecutableInvalid,
        PinRefusal::Managed => Code::AgentRuntimeManaged,
        PinRefusal::Unavailable => Code::TemporarilyUnavailable,
        PinRefusal::Stored(PinStoreFailure::RequestReused) => Code::RequestReused,
        PinRefusal::Stored(PinStoreFailure::Storage) => Code::AgentRuntimeStorageFailed,
        PinRefusal::Stored(PinStoreFailure::Audit) => Code::AgentRuntimeAuditFailed,
    }
}

fn refused(request_id: &str, code: Code, details: &impl serde::Serialize) -> OutgoingMessage {
    match serde_json::to_value(details) {
        Ok(details) => failure_with_details(request_id, code.as_str(), details),
        Err(_) => failure(request_id, code.as_str()),
    }
}

fn digest_fits(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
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
        notes: (!status.notes.is_empty()).then(|| {
            status
                .notes
                .iter()
                .take(nessa_protocol::agents::MAX_RUNTIME_NOTES)
                .map(wire_note)
                .collect()
        }),
        generation: status.generation,
    }
}

fn wire_note(note: &runtimes::RuntimeNote) -> AgentRuntimeNote {
    AgentRuntimeNote {
        kind: match note.kind {
            runtimes::RuntimeNoteKind::ModelInSettings => {
                AgentRuntimeNoteKind::AnthropicModelInSettings
            }
            runtimes::RuntimeNoteKind::CredentialsInShell => {
                AgentRuntimeNoteKind::ProviderCredentialsInShell
            }
        },
        names: note
            .names
            .iter()
            .take(nessa_protocol::agents::MAX_RUNTIME_NOTE_NAMES)
            .cloned()
            .collect(),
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
