use nessa_contract_cloud::shapes::{ArtifactCopyState, CopiesState, CopiesStatus};
use nessa_copies::application::{
    ArtifactCopyState as CopyState, CopiesState as State, CopiesStatus as Status,
};

pub(super) fn status(now: Status) -> CopiesStatus {
    CopiesStatus {
        state: match now.state {
            State::Off => CopiesState::Off,
            State::Starting => CopiesState::Starting,
            State::Copying => CopiesState::Copying,
            State::UpToDate => CopiesState::UpToDate,
            State::Waiting => CopiesState::Waiting,
            State::Full => CopiesState::Full,
            State::Stopping => CopiesState::Stopping,
        },
        waiting: now.waiting,
        copied: now.copied,
        only_here: now.only_here,
        failed: now.failed,
        last_copied_at_ms: now.last_copied_at_ms,
    }
}

pub(super) fn artifact_state(state: CopyState) -> ArtifactCopyState {
    match state {
        CopyState::Off => ArtifactCopyState::Off,
        CopyState::OnlyHere => ArtifactCopyState::OnlyHere,
        CopyState::Waiting => ArtifactCopyState::Waiting,
        CopyState::Copied => ArtifactCopyState::Copied,
        CopyState::Failed => ArtifactCopyState::Failed,
        CopyState::NotCopyable => ArtifactCopyState::NotCopyable,
    }
}
