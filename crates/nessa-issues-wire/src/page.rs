use nessa_issues::domain::{Entry, Issue};

use super::shown::wire_issue;
use super::timeline::shaped_entry;

pub const BUDGET: usize = nessa_product_values::limits::MAX_PAYLOAD_BYTES as usize - 2048;
pub fn json_len<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |text| text.len())
}

pub fn fit<A: serde::Serialize, I, T: serde::Serialize>(
    around: &A,
    items: &[I],
    shown: impl Fn(&I) -> Option<&T>,
) -> usize {
    let mut size = json_len(around);
    let mut kept = 0;
    for item in items {
        let extra = shown(item).map_or(0, |value| json_len(value).saturating_add(1));
        if kept > 0 && size.saturating_add(extra) > BUDGET {
            break;
        }
        size = size.saturating_add(extra);
        kept += 1;
    }
    kept
}

pub fn read_page(
    issue: &Issue,
    entries: &[Entry],
    more: bool,
) -> nessa_contract_work::shapes::IssueReadResult {
    let mut page = nessa_contract_work::shapes::IssueReadResult {
        issue: wire_issue(issue),
        entries: Vec::new(),
        more_entries: more,
    };
    let mut size = json_len(&page);
    let mut kept: Vec<nessa_contract_work::shapes::IssueEntry> = Vec::new();
    for entry in entries.iter().rev() {
        let whole = shaped_entry(entry, false);
        let whole_len = json_len(&whole).saturating_add(1);
        if size.saturating_add(whole_len) <= BUDGET {
            size = size.saturating_add(whole_len);
            kept.push(whole);
            continue;
        }
        let cut = shaped_entry(entry, true);
        let cut_len = json_len(&cut).saturating_add(1);
        if kept.is_empty() || size.saturating_add(cut_len) <= BUDGET {
            size = size.saturating_add(cut_len);
            kept.push(cut);
            continue;
        }
        break;
    }
    if kept.len() < entries.len() {
        page.more_entries = true;
    }
    kept.reverse();
    page.entries = kept;
    page
}
