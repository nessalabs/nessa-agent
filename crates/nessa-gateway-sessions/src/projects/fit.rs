use nessa_contract_sessions::shapes::{Project, ProjectsListResult};
use nessa_conversation::domain::ChannelId;
use nessa_product_values::SharedRefusal;

use crate::room::{Room, Rows};

pub(super) fn page(
    frame: &str,
    mut projects: Vec<Project>,
) -> Result<ProjectsListResult, SharedRefusal> {
    let mut page = ProjectsListResult {
        items: Vec::new(),
        complete: false,
        next: Some(ChannelId::from_random([0; 10]).as_str().to_owned()),
    };
    let mut rows = Rows::of(&mut projects);
    let mut room = Room::beside(frame, &page)?;
    while rows.take_next(&mut room)? {}
    page.complete = !rows.cut;
    page.next = rows
        .kept
        .last()
        .filter(|last| rows.cut && last.project_id != ChannelId::DEFAULT)
        .map(|last| last.project_id.clone());
    page.items = rows.kept;
    Ok(page)
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
