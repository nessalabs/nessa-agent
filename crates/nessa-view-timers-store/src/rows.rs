use std::fmt::Display;

use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, Params, Row};
use nessa_view_timers::application::{By, Cause, Kept, StoreProblem, TimerId};
use nessa_view_timers::domain::{Length, Standing, Timer};

const FIELDS: &str = "SELECT chat, view, label, length_ms, revision,
    standing, ends_ms, left_ms, at_ms, closed FROM timers";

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

impl<'a> Change<'a> {
    pub fn by(cause: Cause, by: &'a By, now: u64) -> Self {
        Self {
            by: Some(by),
            ..Self::by_itself(cause, now)
        }
    }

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
        Cause::Pressed(control) => control.name(),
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
    label: String,
    length: i64,
    revision: i64,
    standing: String,
    ends: Option<i64>,
    left: Option<i64>,
    at: Option<i64>,
    closed: bool,
}

fn raw(row: &Row<'_>) -> nessa_data::local::rusqlite::Result<Raw> {
    Ok(Raw {
        id: TimerId {
            chat: row.get(0)?,
            view: row.get(1)?,
        },
        label: row.get(2)?,
        length: row.get(3)?,
        revision: row.get(4)?,
        standing: row.get(5)?,
        ends: row.get(6)?,
        left: row.get(7)?,
        at: row.get(8)?,
        closed: row.get(9)?,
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
            self.closed,
        )?;
        Some(Kept {
            id: self.id,
            label: self.label,
            timer,
        })
    }
}

fn readable(
    connection: &Connection,
    which: &str,
    params: impl Params,
) -> Result<Vec<Kept>, StoreProblem> {
    let found = listed(connection, which, params)?;
    let all = found.len();
    let kept: Vec<_> = found.into_iter().flatten().collect();
    if kept.len() < all {
        tracing::warn!(left_out = all - kept.len(), "kept timers can't be read");
    }
    Ok(kept)
}

fn listed(
    connection: &Connection,
    which: &str,
    params: impl Params,
) -> Result<Vec<Option<Kept>>, StoreProblem> {
    let mut statement = connection
        .prepare_cached(&format!("{FIELDS} {which}"))
        .map_err(unavailable)?;
    let rows = statement.query_map(params, raw).map_err(unavailable)?;
    rows.map(|row| Ok(row.map_err(unavailable)?.read()))
        .collect()
}

pub fn one(connection: &Connection, id: &TimerId) -> Result<Option<Kept>, StoreProblem> {
    let found = listed(
        connection,
        "WHERE chat = ?1 AND view = ?2",
        params![id.chat, id.view],
    )?;
    let kept = |kept: Option<Kept>| kept.ok_or_else(|| unavailable("a kept timer can't be read"));
    found.into_iter().next().map(kept).transpose()
}

pub fn of_chat(connection: &Connection, chat: &str) -> Result<Vec<Kept>, StoreProblem> {
    readable(
        connection,
        "WHERE chat = ?1 ORDER BY (SELECT max(number) FROM changes
            WHERE changes.chat = timers.chat AND changes.view = timers.view) DESC",
        params![chat],
    )
}

pub fn running(connection: &Connection) -> Result<Vec<Kept>, StoreProblem> {
    readable(
        connection,
        "WHERE standing = 'running' ORDER BY ends_ms",
        [],
    )
}

pub fn rung(connection: &Connection, since: u64) -> Result<Vec<Kept>, StoreProblem> {
    readable(
        connection,
        "WHERE standing = 'finished' AND at_ms >= ?1 ORDER BY at_ms",
        params![whole(since)?],
    )
}

pub fn add(connection: &Connection, kept: &Kept) -> Result<(), StoreProblem> {
    let columns = columns(kept.timer.standing())?;
    connection
        .execute(
            "INSERT INTO timers (chat, view, label, length_ms, revision,
                standing, ends_ms, left_ms, at_ms, closed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                kept.id.chat,
                kept.id.view,
                kept.label,
                whole(kept.timer.length().ms())?,
                kept.timer.revision(),
                columns.standing,
                columns.ends,
                columns.left,
                columns.at,
                kept.timer.is_closed(),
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
                at_ms = ?7, closed = ?8 WHERE chat = ?1 AND view = ?2",
            params![
                id.chat,
                id.view,
                timer.revision(),
                columns.standing,
                columns.ends,
                columns.left,
                columns.at,
                timer.is_closed(),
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

pub fn remove_chat(connection: &Connection, chat: &str) -> Result<(), StoreProblem> {
    connection
        .execute("DELETE FROM timers WHERE chat = ?1", params![chat])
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
             WHERE chat = ?1 AND view = ?2 AND who = ?3 AND request = ?4
             ORDER BY number LIMIT 1",
            params![id.chat, id.view, by.who, by.request],
            |row| row.get(0),
        )
        .optional()
        .map_err(unavailable)
}

fn said(timer: &Timer) -> String {
    let revision = timer.revision();
    let closed = if timer.is_closed() { " closed" } else { "" };
    match timer.standing() {
        Standing::Running { ends_at } => format!("{revision} running ends_at={ends_at}"),
        Standing::Paused { left } => format!("{revision} paused left={left}"),
        Standing::Cancelled { left, at } => {
            format!("{revision} cancelled left={left} at={at}{closed}")
        }
        Standing::Finished { due, rang_at } => {
            format!("{revision} finished due={due} rang_at={rang_at}{closed}")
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
            "INSERT INTO changes (chat, view, cause, who, request, before,
                after, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                kept.id.chat,
                kept.id.view,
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
