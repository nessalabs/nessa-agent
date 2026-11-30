use super::service::{ChangesError, ChangesRead, FileAnswer};
use crate::domain::{ChangedFile, ChangedStatus, MAX_TEXT_BYTES};
use nessa_protocol::product::generated::{
    self as wire, ChangesErrorCode, ChangesFileResult, ChangesReadResult, ChangesRepository,
    ChangesTotals,
};

/// `changes.read`'s answer for `read`; `None` is a folder on another
/// machine.
pub fn read_result(read: Option<&ChangesRead>) -> ChangesReadResult {
    let state = |state: &str| ChangesReadResult {
        state: state.to_owned(),
        version: None,
        root: None,
        repository: None,
        files: None,
        totals: None,
        truncated: None,
    };
    match read {
        None => state("elsewhere"),
        Some(ChangesRead::NotRepository) => state("notRepository"),
        Some(ChangesRead::FolderMissing) => state("folderMissing"),
        Some(ChangesRead::Ready(ready)) => {
            let totals = ready.listing.totals();
            ChangesReadResult {
                state: "ready".into(),
                version: Some(ready.listing.version().to_string()),
                root: Some(ready.root.to_string_lossy().into_owned()),
                repository: Some(ChangesRepository {
                    name: ready.repository.name.clone(),
                    branch: ready.repository.branch.clone(),
                    base_ref: ready.repository.base_ref.clone(),
                    base_commit: ready
                        .repository
                        .base_commit
                        .as_ref()
                        .map(ToString::to_string),
                }),
                files: Some(ready.listing.files().iter().map(changed_file).collect()),
                totals: Some(ChangesTotals {
                    files: totals.files,
                    additions: totals.additions,
                    deletions: totals.deletions,
                }),
                truncated: Some(ready.listing.truncated()),
            }
        }
    }
}

pub fn changed_file(file: &ChangedFile) -> wire::ChangedFile {
    wire::ChangedFile {
        path: file.path.to_string(),
        old_path: file.old_path.as_ref().map(ToString::to_string),
        status: status(file.status),
        additions: file.additions,
        deletions: file.deletions,
        binary: file.binary,
        new_blob: file.new_blob().map(ToString::to_string),
        old_blob: file.old_blob.as_ref().map(ToString::to_string),
        large_stamp: file.large_stamp(),
    }
}

pub fn status(status: ChangedStatus) -> wire::ChangedStatus {
    match status {
        ChangedStatus::Added => wire::ChangedStatus::Added,
        ChangedStatus::Modified => wire::ChangedStatus::Modified,
        ChangedStatus::Deleted => wire::ChangedStatus::Deleted,
        ChangedStatus::Renamed => wire::ChangedStatus::Renamed,
        ChangedStatus::Submodule => wire::ChangedStatus::Submodule,
    }
}

pub fn file_result(answer: FileAnswer) -> ChangesFileResult {
    let state = |state: &str| ChangesFileResult {
        state: state.to_owned(),
        old_text: None,
        new_text: None,
        limit: None,
    };
    match answer {
        FileAnswer::Ready { old_text, new_text } => ChangesFileResult {
            old_text,
            new_text,
            ..state("ready")
        },
        FileAnswer::Binary => state("binary"),
        FileAnswer::TooLarge { .. } => ChangesFileResult {
            limit: Some(MAX_TEXT_BYTES),
            ..state("tooLarge")
        },
        FileAnswer::Changed => state("changed"),
    }
}

/// The wire code for `error`; `None` for a store that did not answer, which
/// the caller reports as temporarily unavailable.
pub fn error_code(error: &ChangesError) -> Option<ChangesErrorCode> {
    Some(match error {
        ChangesError::InvalidRequest(_) => ChangesErrorCode::InvalidRequest,
        ChangesError::GitUnavailable => ChangesErrorCode::ChangesGitUnavailable,
        ChangesError::GitFailed(_) => ChangesErrorCode::ChangesGitFailed,
        ChangesError::Unavailable => ChangesErrorCode::ChangesUnavailable,
        ChangesError::Guide(refusal) => match refusal {
            crate::domain::GuideRefusal::Stale { .. } => ChangesErrorCode::GuideStale,
            crate::domain::GuideRefusal::UnknownPath(_) => ChangesErrorCode::GuideUnknownPath,
            crate::domain::GuideRefusal::Incomplete(_) => ChangesErrorCode::GuideIncomplete,
            crate::domain::GuideRefusal::PartsOutOfRange(_) => {
                ChangesErrorCode::GuidePartsOutOfRange
            }
            crate::domain::GuideRefusal::BadRange(_) => ChangesErrorCode::GuideBadRange,
            crate::domain::GuideRefusal::BadSequence(_) => ChangesErrorCode::GuideBadSequence,
            crate::domain::GuideRefusal::TooLarge(_) => ChangesErrorCode::GuideTooLarge,
        },
        ChangesError::StoreUnavailable => return None,
    })
}

/// What to fix, for a person or an agent reading the refusal.
pub fn error_message(error: &ChangesError) -> String {
    match error {
        ChangesError::InvalidRequest(what) => format!("The request is not valid: {what}."),
        ChangesError::GitUnavailable => {
            "Git 2.40 or newer is not available on this computer.".into()
        }
        ChangesError::GitFailed(line) => line.clone(),
        ChangesError::Unavailable => "The chat's folder is not in a git repository here.".into(),
        ChangesError::Guide(refusal) => refusal.message(),
        ChangesError::StoreUnavailable => "The guide store did not answer.".into(),
    }
}
