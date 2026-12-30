use std::fmt::Display;

use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, Params, Row};
use nessa_view_timers::application::{By, Cause, Kept, Owner, StoreProblem, TimerId};
use nessa_view_timers::domain::{Control, Length, Standing, Timer};

const FIELDS: &str = "SELECT chat, view, organization, person, label, length_ms, revision,
    standing, ends_ms, left_ms, at_ms, chat_went_on FROM timers";

pub fn unavailable(problem: impl Display) -> StoreProblem {
    StoreProblem(problem.to_string())
}

fn whole(ms: u64) -> Result<i64, StoreProblem> {
    i64::try_from(ms).map_err(unavailable)
}

pub struct Change<'a> {
    pub cause: Cause,
    pub by: Option<&'a By>,
    pub now: u64,
}

impl Change<'_> {
    pub fn by_itself(cause: Cause, now: u64) -> Self {
        Self {
            cause,
            by: None,
            now,
        }
    }
}

pub fn named(cause: Cause) -> &'static str {
    match cause {
        Cause::Started => "started",
        Cause::Pressed(Control::Pause) => "pause",
        Cause::Pressed(Control::Resume) => "resume",
        Cause::Pressed(Control::Cancel) => "cancel",
        Cause::Pressed(Control::Undo) => "undo",
        Cause::CameDue => "came_due",
        Cause::ChatWentOn => "chat_went_on",
        Cause::ViewRefused => "view_refused",
        Cause::ChatDeleted => "chat_deleted",
    }
}

struct Columns {
    standing: &'static str,
    ends: Option<i64>,
    left: Option<i64>,
    at: Option<i64>,
}

fn columns(standing: Standing) -> Result<Columns, StoreProblem> {
    let (standing, ends, left, at) = match standing {
        Standing::Running { ends_at } => ("running", Some(ends_at), None, None),
        Standing::Paused { left } => ("paused", None, Some(left), None),
        Standing::Cancelled { left, at } => ("cancelled", None, Some(left), Some(at)),
        Standing::Finished { due, rang_at } => ("finished", Some(due), None, Some(rang_at)),
    };
    Ok(Columns {
        standing,
        ends: ends.map(whole).transpose()?,
        left: left.map(whole).transpose()?,
        at: at.map(whole).transpose()?,
    })
}

struct Raw {
    id: TimerId,
    owner: Owner,
    label: String,
    length: i64,
    revision: i64,
    standing: String,
    ends: Option<i64>,
    left: Option<i64>,
    at: Option<i64>,
    chat_went_on: bool,
}

fn raw(row: &Row<'_>) -> nessa_data::local::rusqlite::Result<Raw> {
    Ok(Raw {
        id: TimerId {
            chat: row.get(0)?,
            view: row.get(1)?,
        },
        owner: Owner {
            organization: row.get(2)?,
            person: row.get(3)?,
        },
        label: row.get(4)?,
        length: row.get(5)?,
        revision: row.get(6)?,
        standing: row.get(7)?,
        ends: row.get(8)?,
        left: row.get(9)?,
        at: row.get(10)?,
        chat_went_on: row.get(11)?,
    })
}

impl Raw {
    fn read(self) -> Option<Kept> {
        let ms = |value: Option<i64>| u64::try_from(value?).ok();
        let standing = match self.standing.as_str() {
            "running" => Standing::Running {
                ends_at: ms(self.ends)?,
            },
            "paused" => Standing::Paused {
                left: ms(self.left)?,
            },
            "cancelled" => Standing::Cancelled {
                left: ms(self.left)?,
                at: ms(self.at)?,
            },
            "finished" => Standing::Finished {
                due: ms(self.ends)?,
                rang_at: ms(self.at)?,
            },
            _ => return None,
        };
        let timer = Timer::read(
            Length::new(ms(Some(self.length))?)?,
            u32::try_from(self.revision).ok()?,
            standing,
            self.chat_went_on,
        )?;
        Some(Kept {
            id: self.id,
            owner: self.owner,
            label: self.label,
            timer,
        })
    }
}

fn listed(
    connection: &Connection,
    which: &str,
    params: impl Params,
) -> Result<Vec<Kept>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(&format!("{FIELDS} {which}"))
        .map_err(unavailable)?;
    let rows = statement.query_map(params, raw).map_err(unavailable)?;
    rows.map(|row| {
        let kept = row.map_err(unavailable)?.read();
        kept.ok_or_else(|| unavailable("a kept timer can't be read"))
    })
    .collect()
}

pub fn one(connection: &Connection, id: &TimerId) -> Result<Option<Kept>, StoreProblem> {
    let found = listed(
        connection,
        "WHERE chat = ?1 AND view = ?2",
        params![id.chat, id.view],
    )?;
    Ok(found.into_iter().next())
}

pub fn of_chat(connection: &Connection, chat: &str) -> Result<Vec<Kept>, StoreProblem> {
    listed(connection, "WHERE chat = ?1 ORDER BY view", params![chat])
}

pub fn running(connection: &Connection) -> Result<Vec<Kept>, StoreProblem> {
    listed(
        connection,
        "WHERE standing = 'running' ORDER BY ends_ms",
        [],
    )
}

pub fn rung(connection: &Connection, owner: &Owner, since: u64) -> Result<Vec<Kept>, StoreProblem> {
    listed(
        connection,
        "WHERE standing = 'finished' AND organization = ?1 AND person = ?2 AND at_ms >= ?3
         ORDER BY at_ms",
        params![owner.organization, owner.person, whole(since)?],
    )
}

pub fn add(connection: &Connection, kept: &Kept) -> Result<(), StoreProblem> {
    let columns = columns(kept.timer.standing())?;
    connection
        .execute(
            "INSERT INTO timers (chat, view, organization, person, label, length_ms, revision,
                standing, ends_ms, left_ms, at_ms, chat_went_on)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                kept.id.chat,
                kept.id.view,
                kept.owner.organization,
                kept.owner.person,
                kept.label,
                whole(kept.timer.length().ms())?,
                kept.timer.revision(),
                columns.standing,
                columns.ends,
                columns.left,
                columns.at,
                kept.timer.has_chat_gone_on(),
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn set(connection: &Connection, id: &TimerId, timer: &Timer) -> Result<(), StoreProblem> {
    let columns = columns(timer.standing())?;
    connection
        .execute(
            "UPDATE timers SET revision = ?3, standing = ?4, ends_ms = ?5, left_ms = ?6,
                at_ms = ?7, chat_went_on = ?8 WHERE chat = ?1 AND view = ?2",
            params![
                id.chat,
                id.view,
                timer.revision(),
                columns.standing,
                columns.ends,
                columns.left,
                columns.at,
                timer.has_chat_gone_on(),
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn remove(connection: &Connection, id: &TimerId) -> Result<(), StoreProblem> {
    connection
        .execute(
            "DELETE FROM timers WHERE chat = ?1 AND view = ?2",
            params![id.chat, id.view],
        )
        .map_err(unavailable)?;
    Ok(())
}

pub fn cause_of(
    connection: &Connection,
    id: &TimerId,
    by: &By,
) -> Result<Option<String>, StoreProblem> {
    connection
        .query_row(
            "SELECT cause FROM changes
             WHERE chat = ?1 AND view = ?2 AND who = ?3 AND request = ?4",
            params![id.chat, id.view, by.who, by.request],
            |row| row.get(0),
        )
        .optional()
        .map_err(unavailable)
}

fn said(timer: &Timer) -> String {
    let revision = timer.revision();
    match timer.standing() {
        Standing::Running { ends_at } => format!("{revision} running ends_at={ends_at}"),
        Standing::Paused { left } => format!("{revision} paused left={left}"),
        Standing::Cancelled { left, at } => format!("{revision} cancelled left={left} at={at}"),
        Standing::Finished { due, rang_at } => {
            format!("{revision} finished due={due} rang_at={rang_at}")
        }
    }
}

pub fn note(
    connection: &Connection,
    kept: &Kept,
    after: Option<&Timer>,
    change: &Change<'_>,
) -> Result<(), StoreProblem> {
    noted(connection, kept, Some(&kept.timer), after, change)
}

pub fn noted(
    connection: &Connection,
    kept: &Kept,
    before: Option<&Timer>,
    after: Option<&Timer>,
    change: &Change<'_>,
) -> Result<(), StoreProblem> {
    connection
        .execute(
            "INSERT INTO changes (chat, view, organization, person, cause, who, request, before,
                after, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                kept.id.chat,
                kept.id.view,
                kept.owner.organization,
                kept.owner.person,
                named(change.cause),
                change.by.map(|by| by.who.as_str()),
                change.by.map(|by| by.request.as_str()),
                before.map(said),
                after.map(said),
                whole(change.now)?,
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}
