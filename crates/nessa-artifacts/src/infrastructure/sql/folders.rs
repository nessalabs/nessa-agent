use super::{
    bump, lock_artifact, lock_scope, made_with, reachable,
    rows::{self, corrupt, Head},
    Event,
};
use crate::application::{
    owner_text, Arrange, ArrangeAsk, Arranged, AuditAction, Changed, Folder, FolderAction,
    FolderAuditEntry, FolderWalk, ListedFolder, RecordsError,
};
use crate::domain::{shown_title, FoldedName, FolderId, Place, ProjectId, Refusal, MAX_RECEIPTS};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName},
};
use nessa_artifacts_core::{
    decide_folder_move, decide_name, decide_new_folder, decide_place, Arrangement, FolderSeen,
    NameFacts, PlaceFacts,
};
use nessa_auth_ports::domain::Owner;
use nessa_data::{params, Row, Tx};
use std::collections::HashMap;

const FOLDER: &str = "id, organization, owner_kind, owner, name, inside, project, change, seq";

type Inside = HashMap<FolderId, Option<FolderId>>;

pub(super) fn folder_id(text: &str) -> Result<FolderId, RecordsError> {
    FolderId::parse(text).ok_or_else(|| corrupt("a folder id"))
}

pub(super) fn project(text: Option<String>) -> Result<Option<ProjectId>, RecordsError> {
    text.map(|text| ProjectId::new(text).ok_or_else(|| corrupt("a project")))
        .transpose()
}

pub(super) fn place(folder: Option<String>, top_of: Option<String>) -> Result<Place, RecordsError> {
    match folder {
        Some(folder) => Ok(Place::Folder(folder_id(&folder)?)),
        None => Ok(Place::top_of(project(top_of)?)),
    }
}

fn listed(row: &Row) -> Result<ListedFolder, RecordsError> {
    let kept_in: Option<String> = row.get(6)?;
    Ok(ListedFolder {
        seq: row.get(8)?,
        folder: Folder {
            id: folder_id(&row.get::<String>(0)?)?,
            owner: rows::owned_by(row, 1)?,
            name: rows::name(row.get(4)?)?,
            place: place(row.get(5)?, kept_in.clone())?,
            project: project(kept_in)?,
            change: row.get(7)?,
        },
    })
}

pub(super) fn folder(tx: &mut dyn Tx, id: &FolderId) -> Result<Option<Folder>, RecordsError> {
    tx.query_opt(
        &format!("SELECT {FOLDER} FROM folders WHERE id = ?"),
        params![id.to_string()],
    )?
    .map(|row| listed(&row).map(|listed| listed.folder))
    .transpose()
}

pub(super) fn walk(tx: &mut dyn Tx, walk: &FolderWalk) -> Result<Vec<ListedFolder>, RecordsError> {
    let after = reachable(walk.after);
    let limit = walk.limit as u64;
    let org = walk.organization.as_ref().map(|org| org.as_str());
    let found = match (org, &walk.project) {
        (Some(org), Some(project)) => tx.query(
            &format!(
                "SELECT {FOLDER} FROM folders
                 WHERE organization = ? AND project = ? AND seq > ? ORDER BY seq LIMIT ?"
            ),
            params![org, project.as_str(), after, limit],
        )?,
        (Some(org), None) => tx.query(
            &format!(
                "SELECT {FOLDER} FROM folders
                 WHERE organization = ? AND seq > ? ORDER BY seq LIMIT ?"
            ),
            params![org, after, limit],
        )?,
        (None, Some(project)) => tx.query(
            &format!(
                "SELECT {FOLDER} FROM folders WHERE project = ? AND seq > ? ORDER BY seq LIMIT ?"
            ),
            params![project.as_str(), after, limit],
        )?,
        (None, None) => tx.query(
            &format!("SELECT {FOLDER} FROM folders WHERE seq > ? ORDER BY seq LIMIT ?"),
            params![after, limit],
        )?,
    };
    found.iter().map(listed).collect()
}

pub(super) fn audit(tx: &mut dyn Tx, id: &FolderId) -> Result<Vec<FolderAuditEntry>, RecordsError> {
    tx.query(
        "SELECT action, change, principal, surface, request, at, before_text, after_text
         FROM folder_audit WHERE folder = ? ORDER BY position",
        params![id.to_string()],
    )?
    .iter()
    .map(|row| {
        let action: String = row.get(0)?;
        Ok(FolderAuditEntry {
            action: FolderAction::ALL
                .into_iter()
                .find(|known| known.as_str() == action)
                .ok_or_else(|| corrupt("a folder audit action"))?,
            folder: *id,
            change: row.get(1)?,
            by: rows::person(row, 2)?,
            at_ms: row.get(5)?,
            before: row.get(6)?,
            after: row.get(7)?,
        })
    })
    .collect()
}

pub(super) fn owns_any(tx: &mut dyn Tx, owner: &Owner) -> Result<bool, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT id FROM folders
             WHERE organization = ? AND owner_kind = ? AND owner = ? LIMIT 1",
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id()
            ],
        )?
        .is_some())
}

fn keep(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    (id, change): (&FolderId, u64),
    action: FolderAction,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<u64, RecordsError> {
    kept_by(tx, &ask.by, ask.at_ms, (id, change), action, before, after)
}

fn kept_by(
    tx: &mut dyn Tx,
    by: &ActionContext,
    at_ms: u64,
    (id, change): (&FolderId, u64),
    action: FolderAction,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<u64, RecordsError> {
    Ok(tx
        .query_one(
            "INSERT INTO folder_audit(folder, change, action, principal, surface, request, at,
                                      before_text, after_text)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING position",
            params![
                id.to_string(),
                change,
                action.as_str(),
                by.principal_id(),
                by.surface_id(),
                by.request_id(),
                at_ms,
                before,
                after
            ],
        )?
        .get(0)?)
}

fn lock_folders(tx: &mut dyn Tx, owner: &Owner) -> Result<Inside, RecordsError> {
    lock_scope(tx, &format!("folders:{}", owner_text(owner)))?;
    tx.query(
        "SELECT id, inside FROM folders WHERE organization = ? AND owner_kind = ? AND owner = ?",
        params![
            owner.organization().as_str(),
            owner.subject().kind(),
            owner.subject().id()
        ],
    )?
    .iter()
    .map(|row| {
        let inside = row
            .get::<Option<String>>(1)?
            .map(|text| folder_id(&text))
            .transpose()?;
        Ok((folder_id(&row.get::<String>(0)?)?, inside))
    })
    .collect()
}

pub(super) fn lock_place(
    tx: &mut dyn Tx,
    owner: &Owner,
    place: &Place,
) -> Result<FolderSeen, RecordsError> {
    let Some(id) = place.folder() else {
        return Ok(FolderSeen::No);
    };
    let Some(found) = folder(tx, &id)? else {
        return Ok(FolderSeen::Gone);
    };
    let held = lock_folders(tx, &found.owner)?;
    Ok(if !held.contains_key(&id) {
        FolderSeen::Gone
    } else if &found.owner != owner {
        FolderSeen::OtherOwner
    } else {
        FolderSeen::There
    })
}

fn into_another_owners(
    tx: &mut dyn Tx,
    held: &Inside,
    into: Option<FolderId>,
) -> Result<bool, RecordsError> {
    match into.filter(|into| !held.contains_key(into)) {
        Some(into) => Ok(folder(tx, &into)?.is_some()),
        None => Ok(false),
    }
}

fn project_of(tx: &mut dyn Tx, place: &Place) -> Result<Option<ProjectId>, RecordsError> {
    match place {
        Place::Folder(id) => Ok(folder(tx, id)?.and_then(|folder| folder.project)),
        Place::Top => Ok(None),
        Place::Project(project) => Ok(Some(project.clone())),
    }
}

fn refused<T>(refusal: Refusal) -> Result<T, RecordsError> {
    Err(RecordsError::Refused(refusal))
}

fn arranged(folder: &Folder, applied: bool) -> Arranged {
    Arranged {
        item: folder.id.to_string(),
        name: folder.name.clone(),
        place: folder.place.clone(),
        change: folder.change,
        applied,
        emptied: Vec::new(),
    }
}

pub(super) fn lock_requests(tx: &mut dyn Tx, principal: &str) -> Result<(), RecordsError> {
    lock_scope(tx, &format!("library:{principal}")).map(|_| ())
}

pub(super) fn arranged_with(
    tx: &mut dyn Tx,
    principal: &str,
    request: &str,
) -> Result<bool, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT position FROM library_receipts WHERE principal = ? AND request = ?",
            params![principal, request],
        )?
        .is_some())
}

pub(super) fn answered(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
) -> Result<Option<Arranged>, RecordsError> {
    let Some(row) = tx.query_opt(
        "SELECT ask, item, name, folder, project, change, applied FROM library_receipts
         WHERE principal = ? AND request = ?",
        params![ask.by.principal_id(), ask.by.request_id()],
    )?
    else {
        return Ok(None);
    };
    if row.get::<String>(0)? != ask.arrange.digest().to_string() {
        return refused(Refusal::RequestConflict);
    }
    Ok(Some(Arranged {
        item: row.get(1)?,
        name: rows::name(row.get(2)?)?,
        place: place(row.get(3)?, row.get(4)?)?,
        change: row.get(5)?,
        applied: row.get::<i64>(6)? != 0,
        emptied: Vec::new(),
    }))
}

fn keep_answer(tx: &mut dyn Tx, ask: &ArrangeAsk, answer: &Arranged) -> Result<(), RecordsError> {
    let principal = ask.by.principal_id();
    let position: u64 = tx
        .query_one(
            "SELECT CAST(COALESCE(MAX(position), 0) + 1 AS BIGINT) FROM library_receipts
             WHERE principal = ?",
            params![principal],
        )?
        .get(0)?;
    tx.execute(
        "INSERT INTO library_receipts(principal, request, ask, position, item, name, folder,
                                      project, change, applied)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            principal,
            ask.by.request_id(),
            ask.arrange.digest().to_string(),
            position,
            answer.item,
            answer.name.as_str(),
            answer.place.folder().map(|id| id.to_string()),
            answer.place.project().map(ProjectId::as_str),
            answer.change,
            i64::from(answer.applied)
        ],
    )?;
    tx.execute(
        "DELETE FROM library_receipts WHERE principal = ? AND position <= ?",
        params![principal, position.saturating_sub(MAX_RECEIPTS)],
    )?;
    Ok(())
}

pub(super) fn arrange(tx: &mut dyn Tx, ask: &ArrangeAsk) -> Result<Arranged, RecordsError> {
    lock_requests(tx, ask.by.principal_id())?;
    if let Some(before) = answered(tx, ask)? {
        return Ok(before);
    }
    if made_with(tx, ask.by.principal_id(), ask.by.request_id())? {
        return refused(Refusal::RequestConflict);
    }
    let answer = match &ask.arrange {
        Arrange::NewFolder {
            owner,
            name,
            place,
            fresh,
        } => make(tx, ask, owner, name, place, fresh)?,
        Arrange::RenameFolder { id, expected, name } => rename(tx, ask, id, expected, name)?,
        Arrange::MoveFolder { id, place } => put(tx, ask, id, place)?,
        Arrange::DeleteFolder { id } => delete(tx, ask, id)?,
        Arrange::RenameArtifact {
            id,
            expected,
            name,
            same_kind,
        } => rename_artifact(tx, ask, id, expected, name, *same_kind)?,
        Arrange::MoveArtifact { id, place } => put_artifact(tx, ask, id, place)?,
    };
    keep_answer(tx, ask, &answer)?;
    Ok(answer)
}

fn make(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    owner: &Owner,
    name: &ArtifactName,
    place: &Place,
    fresh: &FolderId,
) -> Result<Arranged, RecordsError> {
    let held = lock_folders(tx, owner)?;
    if into_another_owners(tx, &held, place.folder())? {
        return refused(Refusal::OtherOwner);
    }
    if let Arrangement::Refused(refusal) = decide_new_folder(
        |id| held.get(&id).copied(),
        held.len() as u64,
        place.folder(),
    ) {
        return refused(refusal);
    }
    let made = Folder {
        id: *fresh,
        owner: owner.clone(),
        name: name.clone(),
        place: place.clone(),
        project: project_of(tx, place)?,
        change: 1,
    };
    let after = format!("{} {}", place, name.as_str());
    let seq = keep(tx, ask, (fresh, 1), FolderAction::Made, None, Some(&after))?;
    tx.execute(
        "INSERT INTO folders(id, organization, owner_kind, owner, name, inside, project, change, seq)
         VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?)",
        params![
            fresh.to_string(),
            owner.organization().as_str(),
            owner.subject().kind(),
            owner.subject().id(),
            name.as_str(),
            place.folder().map(|id| id.to_string()),
            made.project.as_ref().map(ProjectId::as_str),
            seq
        ],
    )?;
    Ok(arranged(&made, true))
}

fn locked(tx: &mut dyn Tx, id: &FolderId) -> Result<Option<(Folder, Inside)>, RecordsError> {
    let Some(found) = folder(tx, id)? else {
        return Ok(None);
    };
    let held = lock_folders(tx, &found.owner)?;
    Ok(folder(tx, id)?.map(|folder| (folder, held)))
}

fn rename(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    id: &FolderId,
    expected: &ArtifactName,
    name: &ArtifactName,
) -> Result<Arranged, RecordsError> {
    let found = locked(tx, id)?;
    let decision = decide_name(NameFacts {
        there: found.is_some(),
        as_read: found
            .as_ref()
            .is_some_and(|(folder, _)| &folder.name == expected),
        same_kind: true,
        same_name: found
            .as_ref()
            .is_some_and(|(folder, _)| &folder.name == name),
    });
    match (decision, found) {
        (Arrangement::Refused(refusal), _) => refused(refusal),
        (_, None) => refused(Refusal::NotFound),
        (Arrangement::Unchanged, Some((folder, _))) => Ok(arranged(&folder, false)),
        (Arrangement::Change, Some((folder, _))) => {
            let change = folder.change.saturating_add(1);
            tx.execute(
                "UPDATE folders SET name = ?, change = ? WHERE id = ?",
                params![name.as_str(), change, id.to_string()],
            )?;
            keep(
                tx,
                ask,
                (id, change),
                FolderAction::Renamed,
                Some(folder.name.as_str()),
                Some(name.as_str()),
            )?;
            Ok(arranged(
                &Folder {
                    name: name.clone(),
                    change,
                    ..folder
                },
                true,
            ))
        }
    }
}

fn held_by(held: &Inside, id: FolderId) -> Vec<FolderId> {
    let mut inside = vec![id];
    let mut next = 0;
    while let Some(&at) = inside.get(next) {
        inside.extend(
            held.iter()
                .filter(|(_, holder)| **holder == Some(at))
                .map(|(folder, _)| *folder),
        );
        next += 1;
    }
    inside
}

fn put(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    id: &FolderId,
    place: &Place,
) -> Result<Arranged, RecordsError> {
    let Some((folder, held)) = locked(tx, id)? else {
        return refused(Refusal::NotFound);
    };
    if into_another_owners(tx, &held, place.folder())? {
        return refused(Refusal::OtherOwner);
    }
    match decide_folder_move(
        |id| held.get(&id).copied(),
        held.keys().copied(),
        *id,
        place.folder(),
        &folder.place == place,
    ) {
        Arrangement::Refused(refusal) => refused(refusal),
        Arrangement::Unchanged => Ok(arranged(&folder, false)),
        Arrangement::Change => {
            let project = project_of(tx, place)?;
            if project != folder.project {
                for inside in held_by(&held, *id) {
                    tx.execute(
                        "UPDATE folders SET project = ? WHERE id = ?",
                        params![project.as_ref().map(ProjectId::as_str), inside.to_string()],
                    )?;
                }
            }
            let moved = place_folder(tx, (&ask.by, ask.at_ms), folder, place)?;
            Ok(arranged(&Folder { project, ..moved }, true))
        }
    }
}

fn place_folder(
    tx: &mut dyn Tx,
    (by, at_ms): (&ActionContext, u64),
    folder: Folder,
    place: &Place,
) -> Result<Folder, RecordsError> {
    let change = folder.change.saturating_add(1);
    tx.execute(
        "UPDATE folders SET inside = ?, change = ? WHERE id = ?",
        params![
            place.folder().map(|id| id.to_string()),
            change,
            folder.id.to_string()
        ],
    )?;
    kept_by(
        tx,
        by,
        at_ms,
        (&folder.id, change),
        FolderAction::Moved,
        Some(&folder.place.to_string()),
        Some(&place.to_string()),
    )?;
    Ok(Folder {
        place: place.clone(),
        change,
        ..folder
    })
}

fn delete(tx: &mut dyn Tx, ask: &ArrangeAsk, id: &FolderId) -> Result<Arranged, RecordsError> {
    let Some((gone, held)) = locked(tx, id)? else {
        return refused(Refusal::NotFound);
    };
    let mut inside: Vec<FolderId> = held
        .iter()
        .filter(|(_, holder)| **holder == Some(*id))
        .map(|(folder, _)| *folder)
        .collect();
    inside.sort_unstable();
    for each in inside {
        if let Some(each) = folder(tx, &each)? {
            place_folder(tx, (&ask.by, ask.at_ms), each, &gone.place)?;
        }
    }
    let event = artifact_event(ask);
    let mut emptied = Vec::new();
    for row in tx.query(
        "SELECT id FROM artifacts WHERE folder = ? ORDER BY id",
        params![id.to_string()],
    )? {
        let artifact = rows::artifact_id(&row.get::<String>(0)?)?;
        if let Some(head) = lock_artifact(tx, &artifact)? {
            if head.place.folder() == Some(*id) {
                emptied.push(place_artifact(tx, &head, &gone.place, &event)?);
            }
        }
    }
    let change = gone.change.saturating_add(1);
    tx.execute("DELETE FROM folders WHERE id = ?", params![id.to_string()])?;
    let before = format!("{} {}", gone.place, gone.name.as_str());
    keep(
        tx,
        ask,
        (id, change),
        FolderAction::Deleted,
        Some(&before),
        None,
    )?;
    Ok(Arranged {
        emptied,
        ..arranged(&Folder { change, ..gone }, true)
    })
}

fn artifact_event(ask: &ArrangeAsk) -> Event<'_> {
    Event {
        conversation: None,
        chat_deleted: false,
        by: &ask.by,
        at_ms: ask.at_ms,
    }
}

pub(super) fn place_artifact(
    tx: &mut dyn Tx,
    head: &Head,
    place: &Place,
    event: &Event<'_>,
) -> Result<Changed, RecordsError> {
    tx.execute(
        "UPDATE artifacts SET folder = ?, project = ? WHERE id = ?",
        params![
            place.folder().map(|id| id.to_string()),
            place.project().map(ProjectId::as_str),
            head.id.to_string()
        ],
    )?;
    let changed = bump(tx, head)?;
    event.keep(
        tx,
        AuditAction::Moved,
        changed,
        Some(&head.place.to_string()),
        Some(&place.to_string()),
    )?;
    Ok(changed)
}

fn shown(head: Head, applied: bool) -> Arranged {
    Arranged {
        item: head.id.to_string(),
        name: head.name,
        place: head.place,
        change: head.change,
        applied,
        emptied: Vec::new(),
    }
}

fn put_artifact(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    id: &ArtifactId,
    place: &Place,
) -> Result<Arranged, RecordsError> {
    let Some(owner) = rows::read_head(tx, id)?.map(|head| head.owner.owner) else {
        return refused(Refusal::NotFound);
    };
    let folder = lock_place(tx, &owner, place)?;
    let head = lock_artifact(tx, id)?;
    let decision = decide_place(PlaceFacts {
        there: head.is_some(),
        same_place: head.as_ref().is_some_and(|head| &head.place == place),
        folder: if head.as_ref().is_some_and(|head| head.owner.owner != owner) {
            FolderSeen::OtherOwner
        } else {
            folder
        },
    });
    match (decision, head) {
        (Arrangement::Refused(refusal), _) => refused(refusal),
        (_, None) => refused(Refusal::NotFound),
        (Arrangement::Unchanged, Some(head)) => Ok(shown(head, false)),
        (Arrangement::Change, Some(head)) => {
            let change = place_artifact(tx, &head, place, &artifact_event(ask))?.change;
            Ok(shown(
                Head {
                    place: place.clone(),
                    change,
                    ..head
                },
                true,
            ))
        }
    }
}

fn rename_artifact(
    tx: &mut dyn Tx,
    ask: &ArrangeAsk,
    id: &ArtifactId,
    expected: &ArtifactName,
    name: &ArtifactName,
    same_kind: bool,
) -> Result<Arranged, RecordsError> {
    let head = lock_artifact(tx, id)?;
    let titled = match &head {
        Some(head) => {
            shown_title(head.renamed, rows::newest_first_line(tx, head)?.as_ref()).is_some()
        }
        None => false,
    };
    let decision = decide_name(NameFacts {
        there: head.is_some(),
        as_read: head.as_ref().is_some_and(|head| &head.name == expected),
        same_kind,
        same_name: head.as_ref().is_some_and(|head| &head.name == name) && !titled,
    });
    match (decision, head) {
        (Arrangement::Refused(refusal), _) => refused(refusal),
        (_, None) => refused(Refusal::NotFound),
        (Arrangement::Unchanged, Some(head)) => Ok(shown(head, false)),
        (Arrangement::Change, Some(head)) => {
            tx.execute(
                "UPDATE artifacts SET name = ?, name_folded = ?, renamed = 1 WHERE id = ?",
                params![
                    name.as_str(),
                    FoldedName::of(name.as_str()).as_str(),
                    id.to_string()
                ],
            )?;
            let changed = bump(tx, &head)?;
            artifact_event(ask).keep(
                tx,
                AuditAction::Renamed,
                changed,
                Some(head.name.as_str()),
                Some(name.as_str()),
            )?;
            Ok(shown(
                Head {
                    name: name.clone(),
                    renamed: true,
                    change: changed.change,
                    ..head
                },
                true,
            ))
        }
    }
}

pub(super) fn leave_folder(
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

pub(super) fn leave_project(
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

pub(super) fn give_all(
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
