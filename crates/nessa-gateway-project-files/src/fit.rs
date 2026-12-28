use nessa_changes::application::{
    Branches, EntryChange, Found, ListedEntry, SearchHit, MAX_BRANCHES,
};
use nessa_changes::domain::{cursor_after, EntryKind};
use nessa_contract_sessions::shapes::{
    ProjectFile, ProjectFileMatch, ProjectFilesListResult, ProjectFilesSearchResult,
    ProjectsListBranchesResult,
};
use nessa_gateway_frame::fit;
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
use nessa_product_values::SharedRefusal;
use serde::Serialize;

pub(super) const MOST_ON_A_PAGE: usize = 1_000;
const AROUND_ROWS_BYTES: usize = 8 * 1024;

fn entry(listed: ListedEntry) -> ProjectFile {
    ProjectFile {
        path: listed.path,
        kind: match listed.kind {
            EntryKind::Folder => "folder",
            EntryKind::File => "file",
        }
        .to_owned(),
        size: listed.size,
        change: listed.change.map(|change| {
            match change {
                EntryChange::Added => "added",
                EntryChange::Modified => "modified",
                EntryChange::Deleted => "deleted",
            }
            .to_owned()
        }),
    }
}

fn cursor(row: &ProjectFile) -> String {
    let kind = match row.kind.as_str() {
        "folder" => EntryKind::Folder,
        _ => EntryKind::File,
    };
    cursor_after(kind, &row.path)
}

fn bytes<T: Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX / 4, |bytes| bytes.len())
}

fn room(beside: usize) -> usize {
    (MAX_PAYLOAD_BYTES as usize).saturating_sub(AROUND_ROWS_BYTES + beside)
}

pub(super) fn page(listed: Vec<ListedEntry>) -> Result<ProjectFilesListResult, SharedRefusal> {
    let next = listed.iter().map(|entry| bytes(&entry.cursor())).max();
    let rows: Vec<_> = listed
        .into_iter()
        .take(MOST_ON_A_PAGE + 1)
        .map(entry)
        .collect();
    let (items, whole) = fit(rows, MOST_ON_A_PAGE, room(next.unwrap_or(0)));
    let next = match (whole, items.last()) {
        (true, _) => None,
        (false, Some(last)) => Some(cursor(last)),
        (false, None) => return Err(SharedRefusal::TooLarge),
    };
    Ok(ProjectFilesListResult { items, next })
}

pub(super) fn found(found: Found<SearchHit>) -> ProjectFilesSearchResult {
    let hits = found.items.into_iter();
    let rows: Vec<_> = hits
        .map(|hit| ProjectFileMatch {
            path: hit.path,
            line: hit.line,
            text: hit.text,
        })
        .collect();
    let most = rows.len();
    let (items, whole) = fit(rows, most, room(0));
    ProjectFilesSearchResult {
        items,
        truncated: found.more || !whole,
    }
}

pub(super) fn branches(found: Branches) -> ProjectsListBranchesResult {
    let (items, whole) = fit(found.names, MAX_BRANCHES, room(bytes(&found.current)));
    ProjectsListBranchesResult {
        items,
        current: found.current,
        truncated: found.more || !whole,
    }
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
