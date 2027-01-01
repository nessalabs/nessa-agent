use super::{
    tool_extract::ExtractedCall, ScorecardMore, ScorecardPart, ScorecardSpot, ScorecardToolAsk,
    ScorecardToolGroup, ScorecardToolGroupKind, ScorecardToolRun, ScorecardToolSection,
    ScorecardToolSectionId, ScorecardToolShow,
};
use std::collections::HashMap;

pub fn group_key_of(kind: ScorecardToolGroupKind, target: &str) -> String {
    format!("{}:{target}", kind.as_str())
}

fn to_tool_run(call: &ExtractedCall) -> ScorecardToolRun {
    ScorecardToolRun {
        id: call.id.clone(),
        turn: call.turn,
        turn_text: call.turn_text.clone(),
        spot: ScorecardSpot {
            turn_id: call.turn_id.clone(),
            tool_call_id: Some(call.tool_call_id.clone()),
        },
        end: call.end.clone(),
    }
}

pub fn groups_of(calls: &[ExtractedCall]) -> Vec<ScorecardToolGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut by_key: HashMap<String, ScorecardToolGroup> = HashMap::new();
    for call in calls {
        let key = group_key_of(call.kind, &call.target);
        let run = to_tool_run(call);
        let failed = u32::from(run.end.is_failed());
        let finished = run.end.is_finished();
        let is_command = call.kind == ScorecardToolGroupKind::Command;
        match by_key.get_mut(&key) {
            None => {
                order.push(key.clone());
                by_key.insert(
                    key.clone(),
                    ScorecardToolGroup {
                        key,
                        kind: call.kind,
                        target: call.target.clone(),
                        runs: 1,
                        failures: failed,
                        is_failing: is_command && finished && failed == 1,
                        latest: run,
                    },
                );
            }
            Some(group) => {
                group.runs = group.runs.saturating_add(1);
                group.failures = group.failures.saturating_add(failed);
                if is_command && finished {
                    group.is_failing = failed == 1;
                }
                group.latest = run;
            }
        }
    }
    let mut list: Vec<ScorecardToolGroup> = order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .collect();
    list.sort_by_key(|a| std::cmp::Reverse(a.runs));
    list
}

fn section_of(kind: ScorecardToolGroupKind) -> ScorecardToolSectionId {
    match kind {
        ScorecardToolGroupKind::Read | ScorecardToolGroupKind::Search => {
            ScorecardToolSectionId::Look
        }
        ScorecardToolGroupKind::Command => ScorecardToolSectionId::Command,
        ScorecardToolGroupKind::Edit => ScorecardToolSectionId::Edit,
        ScorecardToolGroupKind::Other => ScorecardToolSectionId::Other,
    }
}

pub fn sections_shown(show: ScorecardToolShow) -> &'static [ScorecardToolSectionId] {
    match show {
        ScorecardToolShow::Everything => &[
            ScorecardToolSectionId::Failing,
            ScorecardToolSectionId::Command,
            ScorecardToolSectionId::Edit,
            ScorecardToolSectionId::Look,
            ScorecardToolSectionId::Other,
        ],
        ScorecardToolShow::Look => &[ScorecardToolSectionId::Look],
        ScorecardToolShow::Edit => &[ScorecardToolSectionId::Edit],
        ScorecardToolShow::Command => &[ScorecardToolSectionId::Command],
        ScorecardToolShow::Failed => &[ScorecardToolSectionId::Failed],
    }
}

pub fn groups_in(
    calls: &[ExtractedCall],
    ask: &ScorecardToolAsk,
    section: ScorecardToolSectionId,
) -> Vec<ScorecardToolGroup> {
    let words = ask.find.trim().to_lowercase();
    let found: Vec<ScorecardToolGroup> = groups_of(calls)
        .into_iter()
        .filter(|g| words.is_empty() || g.target.to_lowercase().contains(&words))
        .collect();
    match section {
        ScorecardToolSectionId::Failing => found.into_iter().filter(|g| g.is_failing).collect(),
        ScorecardToolSectionId::Failed => {
            let mut failed: Vec<ScorecardToolGroup> =
                found.into_iter().filter(|g| g.failures > 0).collect();
            failed.sort_by_key(|a| std::cmp::Reverse(a.is_failing));
            failed
        }
        other => found
            .into_iter()
            .filter(|g| {
                section_of(g.kind) == other
                    && !(ask.show == ScorecardToolShow::Everything && g.is_failing)
            })
            .collect(),
    }
}

pub fn sections_for_calls(
    calls: &[ExtractedCall],
    ask: &ScorecardToolAsk,
    limit: usize,
) -> Vec<ScorecardToolSection> {
    sections_shown(ask.show)
        .iter()
        .copied()
        .filter_map(|section| {
            let groups = groups_in(calls, ask, section);
            if groups.is_empty() {
                return None;
            }
            let count = match section {
                ScorecardToolSectionId::Failing | ScorecardToolSectionId::Failed => {
                    u32::try_from(groups.len()).unwrap_or(u32::MAX)
                }
                _ => groups
                    .iter()
                    .map(|g| g.runs)
                    .fold(0u32, u32::saturating_add),
            };
            Some(ScorecardToolSection {
                id: section,
                count,
                groups: part_from(groups, 0, limit, |g| g.key.clone()),
            })
        })
        .collect()
}

pub fn runs_for_group(calls: &[ExtractedCall], group_key: &str) -> Vec<ScorecardToolRun> {
    calls
        .iter()
        .filter(|c| group_key_of(c.kind, &c.target) == group_key)
        .rev()
        .map(to_tool_run)
        .collect()
}

pub fn part_from<T>(
    all: Vec<T>,
    start: usize,
    limit: usize,
    key_of: impl Fn(&T) -> String,
) -> ScorecardPart<T> {
    if start >= all.len() {
        return ScorecardPart {
            items: Vec::new(),
            more: None,
        };
    }
    let total_rest = all.len() - start;
    let items: Vec<T> = all.into_iter().skip(start).take(limit).collect();
    let left = total_rest.saturating_sub(items.len());
    let more = match (left > 0, items.last()) {
        (true, Some(last)) => Some(ScorecardMore {
            left: u32::try_from(left).unwrap_or(u32::MAX),
            cursor: key_of(last),
        }),
        _ => None,
    };
    ScorecardPart { items, more }
}

pub fn part_after<T>(
    all: Vec<T>,
    cursor: &str,
    limit: usize,
    match_key: impl Fn(&T) -> &str,
    key_of: impl Fn(&T) -> String,
) -> Option<ScorecardPart<T>> {
    let at = all.iter().position(|item| match_key(item) == cursor)?;
    Some(part_from(all, at + 1, limit, key_of))
}
