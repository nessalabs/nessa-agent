use super::{
    folders, lock_artifact, reachable,
    rows::{self, corrupt},
};
use crate::application::{
    FacetsBound, LibraryFacet, LibraryOrder, LibraryPlace, LibraryWalk, ListedArtifact, Marked,
    OpenedMark, RecordsError,
};
use crate::domain::{first_line_shows, shown_title, FoldedName, Refusal};
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;
use nessa_data::{params, Row, Tx};
use nessa_types::app_identity::ExtensionAppId;
use std::collections::HashMap;

const LISTED: &str =
    "artifacts.id, artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
    artifacts.name, artifacts.made_in, artifacts.created_at, artifacts.change, artifacts.newest,
    artifacts.held, artifacts.folder, artifacts.project, artifacts.renamed, versions.digest, versions.media_type, versions.size, versions.source,
    versions.lease, versions.turn, versions.app, versions.recorded_at, artifacts.recent_at,
    artifacts.seq, opened.at, folders.project, versions.heading";

const NEWEST_VERSION: &str =
    "JOIN versions ON versions.artifact = artifacts.id AND versions.number = artifacts.newest";

fn listed(row: &Row) -> Result<ListedArtifact, RecordsError> {
    let head = rows::head(row)?;
    let opened_at_ms: Option<u64> = row.get(24)?;
    let recent_at: u64 = row.get(22)?;
    Ok(ListedArtifact {
        id: head.id,
        owner: head.owner,
        name: head.name,
        title: shown_title(head.renamed, rows::first_line(row, 26)?.as_ref()).cloned(),
        made_in: head.made_in,
        chats: Vec::new(),
        change: head.change,
        version: head.newest,
        file: rows::file(row, 14)?,
        source: rows::source(row, 17)?,
        recorded_at_ms: row.get(21)?,
        opened_at_ms,
        at: LibraryPlace {
            at: opened_at_ms.map_or(recent_at, |opened| opened.max(recent_at)),
            seq: row.get(23)?,
        },
        project: match head.place.project() {
            Some(project) => Some(project.clone()),
            None => folders::project(row.get(25)?)?,
        },
        place: head.place,
    })
}

fn rows_of(
    tx: &mut dyn Tx,
    condition: &str,
    order: &str,
    args: &[&dyn nessa_data::ToSql],
) -> Result<Vec<ListedArtifact>, RecordsError> {
    tx.query(
        &format!(
            "SELECT {LISTED} FROM artifacts {NEWEST_VERSION}
             LEFT JOIN opened ON opened.artifact = artifacts.id AND opened.person = ?
             LEFT JOIN folders ON folders.id = artifacts.folder
             WHERE {condition} ORDER BY {order} LIMIT ?"
        ),
        args,
    )?
    .iter()
    .map(listed)
    .collect()
}

pub(super) fn walk(
    tx: &mut dyn Tx,
    walk: &LibraryWalk,
) -> Result<Vec<ListedArtifact>, RecordsError> {
    let limit = walk.limit as u64;
    let person = &walk.person;
    let org = walk.organization.as_ref().map(|org| org.as_str());
    let mut page = match walk.order {
        LibraryOrder::Newest { below } => {
            let seq = reachable(below.unwrap_or(u64::MAX));
            match org {
                Some(org) => rows_of(
                    tx,
                    "artifacts.organization = ? AND artifacts.seq < ?",
                    "artifacts.seq DESC",
                    params![person, org, seq, limit],
                )?,
                None => rows_of(
                    tx,
                    "artifacts.seq < ?",
                    "artifacts.seq DESC",
                    params![person, seq, limit],
                )?,
            }
        }
        LibraryOrder::Recent { below } => {
            let below = below.map_or(
                LibraryPlace {
                    at: reachable(u64::MAX),
                    seq: reachable(u64::MAX),
                },
                |below| LibraryPlace {
                    at: reachable(below.at),
                    seq: reachable(below.seq),
                },
            );
            let mut page = match org {
                Some(org) => {
                    let mut rows = rows_of(
                        tx,
                        "artifacts.organization = ?
                           AND (opened.at IS NULL OR opened.at <= artifacts.recent_at)
                           AND (artifacts.recent_at < ? OR (artifacts.recent_at = ? AND artifacts.seq < ?))",
                        "artifacts.recent_at DESC, artifacts.seq DESC",
                        params![person, org, below.at, below.at, below.seq, limit],
                    )?;
                    rows.extend(rows_of(
                        tx,
                        "artifacts.organization = ?
                           AND opened.at > artifacts.recent_at
                           AND (opened.at < ? OR (opened.at = ? AND artifacts.seq < ?))",
                        "opened.at DESC, artifacts.seq DESC",
                        params![person, org, below.at, below.at, below.seq, limit],
                    )?);
                    rows
                }
                None => {
                    let mut rows = rows_of(
                        tx,
                        "(opened.at IS NULL OR opened.at <= artifacts.recent_at)
                           AND (artifacts.recent_at < ? OR (artifacts.recent_at = ? AND artifacts.seq < ?))",
                        "artifacts.recent_at DESC, artifacts.seq DESC",
                        params![person, below.at, below.at, below.seq, limit],
                    )?;
                    rows.extend(rows_of(
                        tx,
                        "opened.at > artifacts.recent_at
                           AND (opened.at < ? OR (opened.at = ? AND artifacts.seq < ?))",
                        "opened.at DESC, artifacts.seq DESC",
                        params![person, below.at, below.at, below.seq, limit],
                    )?);
                    rows
                }
            };
            page.sort_by_key(|row| std::cmp::Reverse(row.at));
            page.truncate(walk.limit);
            page
        }
    };
    let mut chats = chats_of(tx, &page)?;
    for row in &mut page {
        row.chats = chats.remove(&row.id.to_string()).unwrap_or_default();
    }
    Ok(page)
}

fn chats_of(
    tx: &mut dyn Tx,
    page: &[ListedArtifact],
) -> Result<HashMap<String, Vec<ConversationId>>, RecordsError> {
    let mut chats: HashMap<String, Vec<ConversationId>> = HashMap::new();
    if page.is_empty() {
        return Ok(chats);
    }
    let ids: Vec<String> = page.iter().map(|row| row.id.to_string()).collect();
    let args: Vec<&dyn nessa_data::ToSql> =
        ids.iter().map(|id| id as &dyn nessa_data::ToSql).collect();
    for row in tx.query(
        &format!(
            "SELECT artifact, conversation FROM links WHERE artifact IN ({})
             ORDER BY artifact, linked_at, conversation",
            vec!["?"; ids.len()].join(", ")
        ),
        &args,
    )? {
        chats
            .entry(row.get(0)?)
            .or_default()
            .push(rows::conversation(&row.get::<String>(1)?)?);
    }
    Ok(chats)
}

pub(super) fn facets(
    tx: &mut dyn Tx,
    organization: Option<&OrganizationId>,
    name_holds: Option<&FoldedName>,
    bound: FacetsBound,
) -> Result<Option<Vec<LibraryFacet>>, RecordsError> {
    let past = (bound.artifacts + 1) as u64;
    let listed: u64 = match organization {
        Some(org) => tx
            .query_one(
                "SELECT CAST(COUNT(*) AS BIGINT)
                 FROM (SELECT id FROM artifacts WHERE organization = ? LIMIT ?) AS listed",
                params![org.as_str(), past],
            )?
            .get(0)?,
        None => tx
            .query_one(
                "SELECT CAST(COUNT(*) AS BIGINT) FROM (SELECT id FROM artifacts LIMIT ?) AS listed",
                params![past],
            )?
            .get(0)?,
    };
    if listed >= past {
        return Ok(None);
    }
    let [named_shows, renamed_shows] =
        [false, true].map(|renamed| i32::from(first_line_shows(renamed)));
    let (named, holds) = match name_holds {
        None => ("? = '' AND ? = ''".to_owned(), ""),
        Some(holds) => (
            format!(
                "(replace(artifacts.name_folded, ?, '') <> artifacts.name_folded
                  OR (CASE artifacts.renamed WHEN 0 THEN {named_shows} ELSE {renamed_shows} END = 1
                      AND replace(versions.heading_folded, ?, '') <> versions.heading_folded))"
            ),
            holds.as_str(),
        ),
    };
    let limit = (bound.facets + 1) as u64;
    let found = match organization {
        Some(org) => tx.query(
            &format!(
                "SELECT artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
                        links.conversation, versions.media_type, versions.app, artifacts.folder,
                        COALESCE(folders.project, artifacts.project)
                 FROM artifacts {NEWEST_VERSION}
                 LEFT JOIN folders ON folders.id = artifacts.folder
                 LEFT JOIN links ON links.artifact = artifacts.id
                 WHERE artifacts.organization = ? AND {named}
                 GROUP BY artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
                          links.conversation, versions.media_type, versions.app, artifacts.folder,
                          COALESCE(folders.project, artifacts.project)
                 LIMIT ?"
            ),
            params![org.as_str(), holds, holds, limit],
        )?,
        None => tx.query(
            &format!(
                "SELECT artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
                        links.conversation, versions.media_type, versions.app, artifacts.folder,
                        COALESCE(folders.project, artifacts.project)
                 FROM artifacts {NEWEST_VERSION}
                 LEFT JOIN folders ON folders.id = artifacts.folder
                 LEFT JOIN links ON links.artifact = artifacts.id
                 WHERE {named}
                 GROUP BY artifacts.organization, artifacts.owner_kind, artifacts.owner, artifacts.app,
                          links.conversation, versions.media_type, versions.app, artifacts.folder,
                          COALESCE(folders.project, artifacts.project)
                 LIMIT ?"
            ),
            params![holds, holds, limit],
        )?,
    };
    if found.len() > bound.facets {
        return Ok(None);
    }
    found
        .iter()
        .map(|row| {
            Ok(LibraryFacet {
                owner: rows::owner(row, 0)?,
                conversation: row
                    .get::<Option<String>>(4)?
                    .map(|text| rows::conversation(&text))
                    .transpose()?,
                media_type: row.get(5)?,
                app: row
                    .get::<Option<String>>(6)?
                    .map(ExtensionAppId::new)
                    .transpose()
                    .map_err(|_| corrupt("an app"))?,
                folder: row
                    .get::<Option<String>>(7)?
                    .map(|text| folders::folder_id(&text))
                    .transpose()?,
                project: folders::project(row.get(8)?)?,
            })
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

pub(super) fn mark_opened(tx: &mut dyn Tx, mark: &OpenedMark) -> Result<Marked, RecordsError> {
    if lock_artifact(tx, &mark.artifact)?.is_none() {
        return Err(RecordsError::Refused(Refusal::NotFound));
    }
    let written = tx.execute(
        "INSERT INTO opened(person, artifact, at) VALUES (?, ?, ?)
         ON CONFLICT(person, artifact) DO UPDATE SET at = excluded.at
         WHERE excluded.at >= opened.at + CAST(? AS BIGINT)",
        params![
            mark.person,
            mark.artifact.to_string(),
            mark.at_ms,
            mark.forward_ms
        ],
    )?;
    Ok(if written == 1 {
        Marked::Written
    } else {
        Marked::Kept
    })
}
