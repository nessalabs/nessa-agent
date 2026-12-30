use super::super::rows::Head;
use super::super::{lock_artifact, rows, Event};
use super::{
    folder, kept_by, listed, lock_folders, place_artifact, place_folder, project_of, FOLDER,
};
use crate::application::{owner_text, FolderAction, RecordsError};
use crate::domain::{Place, ProjectId};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::domain::Owner;
use nessa_data::{params, Tx};

pub(in crate::infrastructure::sql) fn leave_folder(
    tx: &mut dyn Tx,
    head: Head,
    event: &Event<'_>,
) -> Result<Head, RecordsError> {
    if head.place.folder().is_none() {
        return Ok(head);
    }
    let place = Place::top_of(project_of(tx, &head.place)?);
    let change = place_artifact(tx, &head, &place, event)?.change;
    Ok(Head {
        place,
        change,
        ..head
    })
}

pub(in crate::infrastructure::sql) fn leave_project(
    tx: &mut dyn Tx,
    project: &ProjectId,
    event: &Event<'_>,
) -> Result<(), RecordsError> {
    let mut held = Vec::new();
    for row in tx.query(
        &format!("SELECT {FOLDER} FROM folders WHERE project = ? ORDER BY id"),
        params![project.as_str()],
    )? {
        held.push(listed(&row)?.folder);
    }
    let mut owners: Vec<&Owner> = held.iter().map(|folder| &folder.owner).collect();
    owners.sort_by_key(|owner| owner_text(owner));
    owners.dedup();
    for owner in owners {
        lock_folders(tx, owner)?;
    }
    for id in held.iter().map(|folder| folder.id) {
        let Some(folder) = folder(tx, &id)? else {
            continue;
        };
        if folder.project.as_ref() == Some(project) {
            tx.execute(
                "UPDATE folders SET project = NULL WHERE id = ?",
                params![id.to_string()],
            )?;
            if folder.place.project() == Some(project) {
                place_folder(tx, (event.by, event.at_ms), folder, &Place::Top)?;
            }
        }
    }
    for row in tx.query(
        "SELECT id FROM artifacts WHERE project = ? ORDER BY id",
        params![project.as_str()],
    )? {
        let artifact = rows::artifact_id(&row.get::<String>(0)?)?;
        if let Some(head) = lock_artifact(tx, &artifact)? {
            if head.place.project() == Some(project) {
                place_artifact(tx, &head, &Place::Top, event)?;
            }
        }
    }
    Ok(())
}

pub(in crate::infrastructure::sql) fn give_all(
    tx: &mut dyn Tx,
    to: &Owner,
    by: &ActionContext,
    at_ms: u64,
) -> Result<(), RecordsError> {
    for row in tx.query(
        &format!(
            "SELECT {FOLDER} FROM folders
             WHERE NOT (organization = ? AND owner_kind = ? AND owner = ?) ORDER BY id"
        ),
        params![
            to.organization().as_str(),
            to.subject().kind(),
            to.subject().id()
        ],
    )? {
        let folder = listed(&row)?.folder;
        let change = folder.change.saturating_add(1);
        tx.execute(
            "UPDATE folders SET organization = ?, owner_kind = ?, owner = ?, change = ? WHERE id = ?",
            params![
                to.organization().as_str(),
                to.subject().kind(),
                to.subject().id(),
                change,
                folder.id.to_string()
            ],
        )?;
        kept_by(
            tx,
            by,
            at_ms,
            (&folder.id, change),
            FolderAction::OwnerMoved,
            Some(&owner_text(&folder.owner)),
            Some(&owner_text(to)),
        )?;
    }
    Ok(())
}
