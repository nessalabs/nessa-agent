use std::fmt::Display;

use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use nessa_definitions::application::{
    Asked, Asker, By, Change, ChangeProblem, Decision, Done, Kept, Listed, Made, NewVersion, Page,
    Saved, StoreProblem,
};
use nessa_definitions::domain::{DefinitionId, Files, Kind, Name, Owner, Versions};

pub struct Asking {
    pub owner: Owner,
    pub id: DefinitionId,
    pub by: By,
    pub asked: Asked,
    pub digest: String,
}

pub fn unavailable(problem: impl Display) -> StoreProblem {
    StoreProblem(problem.to_string())
}

pub fn damaged() -> StoreProblem {
    StoreProblem("a kept agent or skill can't be read".into())
}

fn versions_of(latest: i64, in_use: i64, archived: bool) -> Result<Versions, StoreProblem> {
    let number = |number| u32::try_from(number).map_err(unavailable);
    Versions::read(number(latest)?, number(in_use)?, archived).ok_or_else(damaged)
}

pub fn kept(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
) -> Result<Option<Kept>, StoreProblem> {
    let found: Option<(i64, i64, bool, String)> = connection
        .query_row(
            "SELECT d.latest, d.in_use, d.archived, v.digest
             FROM definitions d JOIN versions v USING (organization, person, kind, name)
             WHERE d.organization = ?1 AND d.person = ?2 AND d.kind = ?3 AND d.name = ?4
               AND v.version = d.latest",
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str()
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(unavailable)?;
    found
        .map(|(latest, in_use, archived, latest_digest)| {
            Ok(Kept {
                versions: versions_of(latest, in_use, archived)?,
                latest_digest,
            })
        })
        .transpose()
}

pub fn count(connection: &Connection, owner: &Owner) -> Result<usize, StoreProblem> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM definitions WHERE organization = ?1 AND person = ?2",
            params![owner.organization, owner.person],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    usize::try_from(count).map_err(unavailable)
}

type ListedRow = (String, String, i64, i64, bool, String, i64);

fn listed_row(row: &Row<'_>) -> Result<ListedRow, nessa_data::local::rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
    ))
}

fn listed(
    (kind, name, latest, in_use, archived, description, changed): ListedRow,
) -> Result<Listed, StoreProblem> {
    Ok(Listed {
        id: DefinitionId {
            kind: Kind::read(&kind).ok_or_else(damaged)?,
            name: Name::new(name).map_err(|_| damaged())?,
        },
        description,
        versions: versions_of(latest, in_use, archived)?,
        changed_at_ms: u64::try_from(changed).map_err(unavailable)?,
    })
}

pub fn one(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
) -> Result<Option<Listed>, StoreProblem> {
    connection
        .query_row(
            "SELECT d.kind, d.name, d.latest, d.in_use, d.archived, v.description, d.changed_at_ms
             FROM definitions d JOIN versions v USING (organization, person, kind, name)
             WHERE d.organization = ?1 AND d.person = ?2 AND d.kind = ?3 AND d.name = ?4
               AND v.version = d.in_use",
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str()
            ],
            listed_row,
        )
        .optional()
        .map_err(unavailable)?
        .map(listed)
        .transpose()
}

pub fn page<Raw, Out>(
    rows: impl Iterator<Item = Result<Raw, nessa_data::local::rusqlite::Error>>,
    most: usize,
    read: impl Fn(Raw) -> Result<Out, StoreProblem>,
) -> Result<Page<Out>, StoreProblem> {
    let mut found = Vec::new();
    for row in rows {
        if found.len() == most {
            return Ok(Page {
                rows: found,
                more: true,
            });
        }
        found.push(read(row.map_err(unavailable)?)?);
    }
    Ok(Page {
        rows: found,
        more: false,
    })
}

pub fn one_more(most: usize) -> i64 {
    i64::try_from(most).unwrap_or(i64::MAX).saturating_add(1)
}

pub fn list(
    connection: &Connection,
    owner: &Owner,
    kind: Kind,
    after: Option<&Name>,
    most: usize,
) -> Result<Page<Listed>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(
            "SELECT d.kind, d.name, d.latest, d.in_use, d.archived, v.description, d.changed_at_ms
             FROM definitions d JOIN versions v USING (organization, person, kind, name)
             WHERE d.organization = ?1 AND d.person = ?2 AND d.kind = ?3 AND d.name > ?4
               AND v.version = d.in_use
             ORDER BY d.name LIMIT ?5",
        )
        .map_err(unavailable)?;
    let rows = statement
        .query_map(
            params![
                owner.organization,
                owner.person,
                kind.as_str(),
                after.map_or("", Name::as_str),
                one_more(most)
            ],
            listed_row,
        )
        .map_err(unavailable)?;
    page(rows, most, listed)
}

type MadeRow = (i64, String, String, String, i64);

fn made((version, digest, note, by, at): MadeRow) -> Result<Made, StoreProblem> {
    Ok(Made {
        version: u32::try_from(version).map_err(unavailable)?,
        digest,
        note,
        by,
        at_ms: u64::try_from(at).map_err(unavailable)?,
    })
}

pub fn versions(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
    before: Option<u32>,
    most: usize,
) -> Result<Page<Made>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(
            "SELECT version, digest, note, who, at_ms FROM versions
             WHERE organization = ?1 AND person = ?2 AND kind = ?3 AND name = ?4 AND version < ?5
             ORDER BY version DESC LIMIT ?6",
        )
        .map_err(unavailable)?;
    let rows = statement
        .query_map(
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str(),
                before.map_or(i64::MAX, i64::from),
                one_more(most)
            ],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .map_err(unavailable)?;
    page(rows, most, made)
}

pub fn version(
    connection: &Connection,
    owner: &Owner,
    id: &DefinitionId,
    version: u32,
) -> Result<Option<Saved>, StoreProblem> {
    let found: Option<(MadeRow, String)> = connection
        .query_row(
            "SELECT version, digest, note, who, at_ms, files FROM versions
             WHERE organization = ?1 AND person = ?2 AND kind = ?3 AND name = ?4 AND version = ?5",
            params![
                owner.organization,
                owner.person,
                id.kind.as_str(),
                id.name.as_str(),
                version
            ],
            |row| {
                let made = (
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                );
                Ok((made, row.get(5)?))
            },
        )
        .optional()
        .map_err(unavailable)?;
    let Some((row, files)) = found else {
        return Ok(None);
    };
    let files: Vec<(String, String)> = serde_json::from_str(&files).map_err(unavailable)?;
    let files = Files::new(files).map_err(|_| damaged())?;
    let made = made(row)?;
    if files.digest() != made.digest {
        return Err(damaged());
    }
    Ok(Some(Saved { made, files }))
}

pub fn repeated(
    connection: &Connection,
    asking: &Asking,
) -> Result<Option<Result<Done, ChangeProblem>>, StoreProblem> {
    type Found = (String, String, String, String, i64, i64, i64, bool);
    let found: Option<Found> = connection
        .query_row(
            "SELECT kind, name, asked, digest, version, latest, in_use, archived FROM changes
             WHERE organization = ?1 AND person = ?2 AND who = ?3 AND request = ?4",
            params![
                asking.owner.organization,
                asking.owner.person,
                asking.by.who,
                asking.by.request
            ],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(unavailable)?;
    let Some((kind, name, asked, digest, version, latest, in_use, archived)) = found else {
        return Ok(None);
    };
    let same = kind == asking.id.kind.as_str()
        && name == asking.id.name.as_str()
        && asked == asking.asked.as_str()
        && digest == asking.digest;
    if !same {
        return Ok(Some(Err(ChangeProblem::RequestReused)));
    }
    Ok(Some(Ok(Done {
        versions: versions_of(latest, in_use, archived)?,
        version: u32::try_from(version).map_err(unavailable)?,
    })))
}

pub fn set(
    transaction: &Transaction<'_>,
    asking: &Asking,
    versions: Versions,
    at: i64,
) -> Result<(), StoreProblem> {
    transaction
        .execute(
            "INSERT INTO definitions
             (organization, person, kind, name, latest, in_use, archived, changed_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (organization, person, kind, name) DO UPDATE SET
                latest = excluded.latest,
                in_use = excluded.in_use,
                archived = excluded.archived,
                changed_at_ms = excluded.changed_at_ms",
            params![
                asking.owner.organization,
                asking.owner.person,
                asking.id.kind.as_str(),
                asking.id.name.as_str(),
                versions.latest(),
                versions.in_use(),
                versions.archived(),
                at
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn add(
    transaction: &Transaction<'_>,
    asking: &Asking,
    version: u32,
    new: &NewVersion,
    at: i64,
) -> Result<(), StoreProblem> {
    let files: Vec<_> = new.files.iter().collect();
    transaction
        .execute(
            "INSERT INTO versions
             (organization, person, kind, name, version, description, digest, note, files, who, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                asking.owner.organization,
                asking.owner.person,
                asking.id.kind.as_str(),
                asking.id.name.as_str(),
                version,
                new.description,
                new.digest,
                new.note,
                serde_json::to_string(&files).map_err(unavailable)?,
                asking.by.who,
                at
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn note(
    transaction: &Transaction<'_>,
    asking: &Asking,
    before: Option<Versions>,
    change: &Change,
    at: i64,
) -> Result<(), StoreProblem> {
    transaction
        .execute(
            "INSERT INTO changes
             (organization, person, who, request, kind, name, asked, digest, version,
              was_latest, was_in_use, was_archived, latest, in_use, archived, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                asking.owner.organization,
                asking.owner.person,
                asking.by.who,
                asking.by.request,
                asking.id.kind.as_str(),
                asking.id.name.as_str(),
                asking.asked.as_str(),
                asking.digest,
                change.version,
                before.map(Versions::latest),
                before.map(Versions::in_use),
                before.map(Versions::archived),
                change.after.latest(),
                change.after.in_use(),
                change.after.archived(),
                at
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn decided(
    connection: &Connection,
    owner: &Owner,
    asker: &Asker,
    decision: &Decision,
    at: i64,
) -> Result<(), StoreProblem> {
    let mut policies = decision.policies.clone();
    policies.sort();
    let mut insert = connection
        .prepare_cached(
            "INSERT INTO decisions
             (organization, person, who, admission, through, call, allowed, policies, times,
              first_at_ms, last_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)
             ON CONFLICT DO UPDATE SET times = times + 1, last_at_ms = excluded.last_at_ms",
        )
        .map_err(unavailable)?;
    insert
        .execute(params![
            owner.organization,
            owner.person,
            asker.who,
            asker.admission.as_str(),
            asker.through,
            asker.call,
            decision.allowed,
            policies.join(" "),
            at
        ])
        .map_err(unavailable)?;
    Ok(())
}
