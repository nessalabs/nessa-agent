use nessa_contract_sessions::shapes::{
    DecisionsGetHelperQueueResult, DecisionsGetOverviewResult, DecisionsListSettledResult,
};
use nessa_conversation::application::DecisionLogPageResult;
use nessa_product_values::SharedRefusal;

use super::answers::log_row;
use crate::room::{bytes_of, Room, Rows};

fn cursor_bytes(cursor: Option<&str>) -> Result<usize, SharedRefusal> {
    cursor.map_or(Ok(0), |cursor| {
        Ok(r#","cursor":"#.len() + bytes_of(&cursor)?)
    })
}

pub(super) fn log(
    frame: &str,
    page: DecisionLogPageResult,
) -> Result<DecisionsListSettledResult, SharedRefusal> {
    let mut answer = DecisionsListSettledResult {
        items: Vec::new(),
        next: None,
    };
    if page.rows.is_empty() {
        answer.next = page.next_cursor;
        Room::beside(frame, &answer)?;
        return Ok(answer);
    }
    let mut room = Room::beside(frame, &answer)?;
    let total = page.rows.len();
    for (index, entry) in page.rows.into_iter().enumerate() {
        let cursor = if index + 1 < total {
            Some(entry.row.rowid.to_string())
        } else {
            page.next_cursor.clone()
        };
        let row = log_row(entry);
        let bytes = bytes_of(&row)? + usize::from(index > 0);
        if !room.holds(bytes + cursor_bytes(cursor.as_deref())?) {
            break;
        }
        room.takes_bytes(bytes);
        answer.items.push(row);
        answer.next = cursor;
    }
    if answer.items.is_empty() {
        return Err(SharedRefusal::TooLarge);
    }
    Ok(answer)
}

pub(super) fn overview(
    frame: &str,
    mut answer: DecisionsGetOverviewResult,
) -> Result<DecisionsGetOverviewResult, SharedRefusal> {
    let mut projects = std::mem::take(&mut answer.projects);
    let mut recent = Rows::of(&mut answer.recent);
    let mut proposals = Rows::of(&mut answer.proposals);
    let mut guesses = Rows::of(&mut answer.guesses);
    let mut notes = Rows::of(&mut answer.notes);
    let mut room = Room::beside(frame, &answer)?;

    let asked_about = projects
        .iter()
        .position(|project| Some(&project.project_id) == answer.project_id.as_ref())
        .map(|place| (place, projects.remove(place)));
    let mut projects = Rows::of(&mut projects);
    let asked_about = match asked_about {
        Some((place, project)) if room.takes(&project, 0)? => {
            projects = projects.after_another();
            Some((place, project))
        }
        Some(_) => {
            answer.truncated = true;
            None
        }
        None => None,
    };

    while projects.take_next(&mut room)?
        | recent.take_next(&mut room)?
        | proposals.take_next(&mut room)?
        | guesses.take_next(&mut room)?
        | notes.take_next(&mut room)?
    {}

    answer.truncated |= projects.cut || recent.cut || proposals.cut || guesses.cut;
    answer.notes_truncated |= notes.cut;
    answer.projects = projects.kept;
    if let Some((place, project)) = asked_about {
        let place = place.min(answer.projects.len());
        answer.projects.insert(place, project);
    }
    answer.recent = recent.kept;
    answer.proposals = proposals.kept;
    answer.guesses = guesses.kept;
    answer.notes = notes.kept;
    Ok(answer)
}

pub(super) fn queue(
    frame: &str,
    mut answer: DecisionsGetHelperQueueResult,
) -> Result<DecisionsGetHelperQueueResult, SharedRefusal> {
    let mut returned = Rows::of(&mut answer.returned);
    let mut answered = Rows::of(&mut answer.answered);
    let mut room = Room::beside(frame, &answer)?;
    loop {
        let answered_is_newer = match (returned.peek(), answered.peek()) {
            (None, None) => break,
            (back, Some(done)) => back.is_none_or(|back| done.at_ms >= back.at_ms),
            (Some(_), None) => false,
        };
        let kept = if answered_is_newer {
            answered.take_next(&mut room)?
        } else {
            returned.take_next(&mut room)?
        };
        if !kept {
            answer.truncated = true;
            break;
        }
    }
    answer.returned = returned.kept;
    answer.answered = answered.kept;
    Ok(answer)
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
