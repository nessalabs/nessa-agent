use nessa_protocol::product::generated::{
    AgentRuntimeInvalidReason, AgentRuntimeNote, AgentRuntimeNoteKind, AgentRuntimeState,
    AgentRuntimeStatus,
};
use nessa_types::agents::runtimes::{self, InvalidReason, RuntimeState};

pub(super) fn status(status: &runtimes::AgentRuntimeStatus) -> AgentRuntimeStatus {
    AgentRuntimeStatus {
        agent: status.agent.name().into(),
        state: state(status.state),
        provisional: status.provisional,
        pinned: status.pinned,
        path: status.path.clone(),
        version: status.version.clone(),
        required: status.required.clone(),
        newer_path: status.newer_path.clone(),
        invalid_reason: status.invalid_reason.map(reason),
        install_command: status.install_command.clone(),
        update_command: status.update_command.clone(),
        notes: (!status.notes.is_empty()).then(|| {
            status
                .notes
                .iter()
                .take(nessa_protocol::agents::MAX_RUNTIME_NOTES)
                .map(note)
                .collect()
        }),
        generation: status.generation,
    }
}

fn note(note: &runtimes::RuntimeNote) -> AgentRuntimeNote {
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

fn state(state: RuntimeState) -> AgentRuntimeState {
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

pub(super) fn reason(reason: InvalidReason) -> AgentRuntimeInvalidReason {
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

pub(super) fn whole_milliseconds(wait: std::time::Duration) -> u64 {
    u64::try_from(wait.as_nanos().div_ceil(1_000_000))
        .unwrap_or(u64::MAX)
        .max(1)
}
