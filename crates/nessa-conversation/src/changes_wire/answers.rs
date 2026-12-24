use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_changes::application::{ChangesError, ChangesRead, FileAnswer};
use nessa_changes::domain::{ChangedFile, ChangedStatus, MAX_TEXT_BYTES};
use nessa_contract_sessions::shapes::{
    ChangesErrorCode, ChangesListResult, ChangesReadFileResult, ChangesRepository, ChangesTotals,
};

/// The most bytes of JSON one `changes.list` page takes.
pub const MAX_PAGE_BYTES: usize = 61_440;
/// The most rows one `changes.list` page holds.
pub const MAX_PAGE_ROWS: usize = 256;

/// `changes.list`'s answer for `read` from row `offset`; `None` read is a
/// folder on another machine. A page ends before its JSON would pass
/// [`MAX_PAGE_BYTES`], holds at most [`MAX_PAGE_ROWS`] rows and at least
/// one unless the listing is empty. `None` when `offset` is past the last
/// row of a listing that has rows.
pub fn read_result(read: Option<&ChangesRead>, offset: u64) -> Option<ChangesListResult> {
    let state = |state: &str| ChangesListResult {
        state: state.to_owned(),
        version: None,
        root: None,
        repository: None,
        items: None,
        offset: None,
        next: None,
        totals: None,
        truncated: None,
    };
    let ready = match read {
        None => return Some(state("elsewhere")),
        Some(ChangesRead::Moved) => return Some(state("moved")),
        Some(ChangesRead::NotRepository) => return Some(state("notRepository")),
        Some(ChangesRead::FolderMissing) => return Some(state("folderMissing")),
        Some(ChangesRead::Ready(ready)) => ready,
    };
    let rows = ready.listing.files();
    let start = usize::try_from(offset).ok()?;
    if start > rows.len() || (start == rows.len() && !rows.is_empty()) {
        return None;
    }
    let totals = ready.listing.totals();
    let mut page = ChangesListResult {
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
        items: Some(Vec::new()),
        offset: Some(offset),
        next: Some(rows.len() as u64),
        totals: Some(ChangesTotals {
            files: totals.files,
            additions: totals.additions,
            deletions: totals.deletions,
        }),
        truncated: Some(ready.listing.truncated()),
    };
    let mut bytes = json_bytes(&page);
    let mut taken = Vec::new();
    for file in rows.iter().skip(start).take(MAX_PAGE_ROWS) {
        let row = changed_file(file);
        let cost = json_bytes(&row) + 1;
        if !taken.is_empty() && bytes + cost > MAX_PAGE_BYTES {
            break;
        }
        bytes += cost;
        taken.push(row);
    }
    let end = start + taken.len();
    page.items = Some(taken);
    page.next = (end < rows.len()).then_some(end as u64);
    Some(page)
}

fn json_bytes<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX / 2, |bytes| bytes.len())
}

pub fn changed_file(file: &ChangedFile) -> nessa_contract_sessions::shapes::ChangedFile {
    nessa_contract_sessions::shapes::ChangedFile {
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

pub fn status(status: ChangedStatus) -> nessa_contract_sessions::shapes::ChangedStatus {
    match status {
        ChangedStatus::Added => nessa_contract_sessions::shapes::ChangedStatus::Added,
        ChangedStatus::Modified => nessa_contract_sessions::shapes::ChangedStatus::Modified,
        ChangedStatus::Deleted => nessa_contract_sessions::shapes::ChangedStatus::Deleted,
        ChangedStatus::Renamed => nessa_contract_sessions::shapes::ChangedStatus::Renamed,
        ChangedStatus::Submodule => nessa_contract_sessions::shapes::ChangedStatus::Submodule,
    }
}

pub fn file_result(answer: FileAnswer) -> ChangesReadFileResult {
    let state = |state: &str| ChangesReadFileResult {
        state: state.to_owned(),
        size: None,
        offset: None,
        data: None,
        limit: None,
    };
    match answer {
        FileAnswer::Ready { size, offset, data } => ChangesReadFileResult {
            size: Some(size),
            offset: Some(offset),
            data: Some(STANDARD.encode(data)),
            ..state("ready")
        },
        FileAnswer::Binary => state("binary"),
        FileAnswer::TooLarge { .. } => ChangesReadFileResult {
            limit: Some(MAX_TEXT_BYTES),
            ..state("tooLarge")
        },
        FileAnswer::Changed => state("changed"),
        FileAnswer::Missing => state("missing"),
        FileAnswer::Moved => state("moved"),
    }
}

/// The wire code for `error`; `None` for a store that did not answer, which
/// the caller reports as temporarily unavailable.
pub fn error_code(error: &ChangesError) -> Option<ChangesErrorCode> {
    Some(match error {
        ChangesError::InvalidRequest(_) => ChangesErrorCode::InvalidRequest,
        ChangesError::GitUnavailable => ChangesErrorCode::ChangesGitUnavailable,
        ChangesError::GitFailed(_) => ChangesErrorCode::ChangesGitFailed,
        ChangesError::Unavailable => ChangesErrorCode::NotARepository,
        ChangesError::Guide(refusal) => match refusal {
            nessa_changes::domain::GuideRefusal::Stale { .. } => ChangesErrorCode::RevisionMoved,
            nessa_changes::domain::GuideRefusal::UnknownPath(_) => {
                ChangesErrorCode::GuideUnknownPath
            }
            nessa_changes::domain::GuideRefusal::Incomplete(_) => ChangesErrorCode::GuideIncomplete,
            nessa_changes::domain::GuideRefusal::PartsOutOfRange(_) => {
                ChangesErrorCode::GuidePartsOutOfRange
            }
            nessa_changes::domain::GuideRefusal::BadRange(_) => ChangesErrorCode::GuideBadRange,
            nessa_changes::domain::GuideRefusal::BadSequence(_) => {
                ChangesErrorCode::GuideBadSequence
            }
            nessa_changes::domain::GuideRefusal::TooLarge(_) => ChangesErrorCode::GuideTooLarge,
        },
        ChangesError::StoreUnavailable => return None,
    })
}

/// What to fix, for a person or an agent reading the refusal.
pub fn error_message(error: &ChangesError) -> String {
    match error {
        ChangesError::InvalidRequest(what) => format!("The request is not valid: {what}."),
        ChangesError::GitUnavailable => {
            "Git 2.44 or newer is not available on this computer.".into()
        }
        ChangesError::GitFailed(line) => line.clone(),
        ChangesError::Unavailable => "The chat's folder is not in a git repository here.".into(),
        ChangesError::Guide(refusal) => refusal.message(),
        ChangesError::StoreUnavailable => "The guide store did not answer.".into(),
    }
}

#[cfg(test)]
#[path = "../../tests/changes_wire/answers.rs"]
mod tests;
