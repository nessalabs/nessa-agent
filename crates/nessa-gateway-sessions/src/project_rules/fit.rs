use nessa_contract_sessions::shapes::{
    ProjectRuleHistoryEntry, ProjectRuleRecord, ProjectsChangeRuleResult, ProjectsListRulesResult,
};
use nessa_product_values::SharedRefusal;

use crate::room::{Room, Rows};

type History = Vec<ProjectRuleHistoryEntry>;

pub(super) fn rules(
    frame: &str,
    mut answer: ProjectsListRulesResult,
) -> Result<ProjectsListRulesResult, SharedRefusal> {
    let mut histories: Vec<History> = answer
        .items
        .iter_mut()
        .map(|rule| rule.history.take().unwrap_or_default())
        .collect();
    let mut rules = Rows::of(&mut answer.items);
    let mut proposals = Rows::of(&mut answer.proposals);
    let mut room = Room::beside(frame, &answer)?;
    while rules.take_next(&mut room)? | proposals.take_next(&mut room)? {}
    answer.items = rules.kept;
    answer.proposals = proposals.kept;
    let cut = newest_history(&mut answer.items, &mut histories, &mut room)?;
    answer.truncated = rules.cut || proposals.cut || cut;
    Ok(answer)
}

fn newest_history(
    rules: &mut [ProjectRuleRecord],
    histories: &mut [History],
    room: &mut Room,
) -> Result<bool, SharedRefusal> {
    let mut cut = false;
    let mut growing: Vec<usize> = (0..rules.len())
        .filter(|&at| !histories[at].is_empty())
        .collect();
    while !growing.is_empty() {
        let mut still = Vec::with_capacity(growing.len());
        for at in growing {
            let Some(entry) = histories[at].pop() else {
                continue;
            };
            let kept = &mut rules[at].history;
            let around = if kept.is_none() {
                r#","history":[]"#.len()
            } else {
                1
            };
            if !room.takes(&entry, around)? {
                cut = true;
                continue;
            }
            kept.get_or_insert_with(Vec::new).push(entry);
            if !histories[at].is_empty() {
                still.push(at);
            }
        }
        growing = still;
    }
    for history in rules.iter_mut().filter_map(|rule| rule.history.as_mut()) {
        history.reverse();
    }
    Ok(cut)
}

pub(super) fn change(
    frame: &str,
    mut answer: ProjectsChangeRuleResult,
) -> Result<ProjectsChangeRuleResult, SharedRefusal> {
    if Room::beside(frame, &answer).is_ok() {
        return Ok(answer);
    }
    let history = answer.rule.as_mut().and_then(|rule| rule.history.take());
    let Some(mut history) = history.filter(|history| !history.is_empty()) else {
        return Err(SharedRefusal::TooLarge);
    };
    answer.truncated = true;
    let mut room = Room::beside(frame, &answer)?;
    let newer = history.split_off(1);
    if let Some(rule) = answer.rule.as_mut() {
        newest_history(std::slice::from_mut(rule), &mut [newer], &mut room)?;
    }
    Ok(answer)
}

#[cfg(test)]
#[path = "../../tests/fit/project_rules.rs"]
mod tests;
