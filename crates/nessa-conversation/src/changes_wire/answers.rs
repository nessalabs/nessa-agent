use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_changes::application::{ChangesError, ChangesRead, ChatTurns, FileAnswer, TurnFacts};
use nessa_changes::domain::{
    ChangedFile, ChangedStatus, GuideRefusal, KeptTurn, MAX_KEPT_TURNS, MAX_TEXT_BYTES,
};
use nessa_contract_sessions::shapes::{
    ChangesErrorCode, ChangesListResult, ChangesListTurnsResult, ChangesOtherFile, ChangesOthers,
    ChangesReadFileResult, ChangesRepository, ChangesTotals, ChangesTurn,
};
use serde_json::{json, Value};

pub const MAX_PAGE_BYTES: usize = 61_440;
pub const MAX_PAGE_ROWS: usize = 256;
const MAX_OTHERS: usize = 50;
const MAX_OTHERS_BYTES: usize = 16_384;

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
        others: None,
    };
    let ready = match read {
        None => return Some(state("elsewhere")),
        Some(ChangesRead::Moved) => return Some(state("moved")),
        Some(ChangesRead::NotRepository) => return Some(state("notRepository")),
        Some(ChangesRead::FolderMissing) => return Some(state("folderMissing")),
        Some(ChangesRead::TurnNotKept) => return Some(state("turnNotKept")),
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
            github: ready.repository.github.clone(),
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
        others: ready.turn.as_ref().filter(|_| offset == 0).and_then(others),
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

fn others(turn: &TurnFacts) -> Option<ChangesOthers> {
    let mut items = Vec::new();
    let mut bytes = 0;
    for other in turn.others.iter().take(MAX_OTHERS) {
        let row = ChangesOtherFile {
            path: other.path.to_string(),
            session_id: other.chat.clone(),
        };
        bytes += json_bytes(&row) + 1;
        if bytes > MAX_OTHERS_BYTES {
            break;
        }
        items.push(row);
    }
    (!turn.others.is_empty()).then_some(ChangesOthers {
        files: turn.others.len() as u64,
        items,
    })
}

pub fn turns_result(of: &ChatTurns) -> ChangesListTurnsResult {
    let mut told = ChangesListTurnsResult {
        items: Vec::new(),
        earlier: false,
        keeping: of.is_keeping,
    };
    let mut bytes = json_bytes(&told);
    for turn in of.turns.iter().rev().take(MAX_KEPT_TURNS) {
        let row = changes_turn(turn);
        bytes += json_bytes(&row) + 1;
        if bytes > MAX_PAGE_BYTES {
            break;
        }
        told.items.push(row);
    }
    told.earlier = told.items.len() < of.turns.len();
    told.items.reverse();
    told
}

fn changes_turn(turn: &KeptTurn) -> ChangesTurn {
    let kept = turn.kept.as_ref();
    ChangesTurn {
        turn_id: turn.execution.clone(),
        state: kept.map_or("notKept", |_| "kept").to_owned(),
        changed: kept.map(|kept| ChangesTotals {
            files: kept.counts.files,
            additions: kept.counts.additions,
            deletions: kept.counts.deletions,
        }),
        others: kept.map(|kept| kept.counts.others),
        truncated: kept.map(|kept| !kept.is_whole),
    }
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

pub fn error_code(error: &ChangesError) -> Option<ChangesErrorCode> {
    Some(match error {
        ChangesError::InvalidRequest(_) => ChangesErrorCode::InvalidRequest,
        ChangesError::GitUnavailable => ChangesErrorCode::ChangesGitUnavailable,
        ChangesError::GitFailed(_) => ChangesErrorCode::ChangesGitFailed,
        ChangesError::Unavailable => ChangesErrorCode::NotARepository,
        ChangesError::Guide(refusal) => match refusal {
            GuideRefusal::Stale { .. } => ChangesErrorCode::RevisionMoved,
            GuideRefusal::UnknownPath(_) => ChangesErrorCode::GuideUnknownPath,
            GuideRefusal::Incomplete(_) => ChangesErrorCode::GuideIncomplete,
            GuideRefusal::PartsOutOfRange(_) => ChangesErrorCode::GuidePartsOutOfRange,
            GuideRefusal::BadRange(_) => ChangesErrorCode::GuideBadRange,
            GuideRefusal::BadSequence(_) => ChangesErrorCode::GuideBadSequence,
            GuideRefusal::TooLarge(_) => ChangesErrorCode::GuideTooLarge,
        },
        ChangesError::StoreUnavailable => return None,
    })
}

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

pub fn told_to_agent(error: &ChangesError) -> Option<Value> {
    let code = error_code(error)?;
    let mut told = json!({"error": code.as_str(), "message": error_message(error)});
    if let ChangesError::Guide(GuideRefusal::Stale { current }) = error {
        told["currentVersion"] = json!(current.as_str());
    }
    Some(json!({
        "content": [{"type": "text", "text": told.to_string()}],
        "structuredContent": told,
        "isError": true,
    }))
}

#[cfg(test)]
#[path = "../../tests/changes_wire/answers.rs"]
mod tests;
