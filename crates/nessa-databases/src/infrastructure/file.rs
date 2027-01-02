use crate::part::{field, listed, Part};
use crate::{Answer, Asked, Column, Field, PointsTo, Refusal, TableName, MOST_TABLES};
use nessa_databases_core::{Kind, BESIDE_SQLITE};
use nessa_databases_talk::{written, Table, MAX_CELL_CHARS, MOST_BYTES_OF_A_COPY};
use nessa_timer::clock;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::config::DbConfig;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::limits::Limit;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, Error, ErrorCode, OpenFlags, OptionalExtension};
use std::ffi::OsStr;
use std::fs::{metadata, symlink_metadata, File, Metadata, OpenOptions, Permissions};
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

const ALL_AT_ONCE: i32 = -1;
const STEPS_BETWEEN_LOOKS: i32 = 1_000;
const MOST_MEMORY: i64 = 256 * 1024 * 1024;
const MOST_BYTES_IN_A_VALUE: i32 = 64 * 1024 * 1024;
const WAITS_TO_COPY: Duration = Duration::from_secs(3);
const BETWEEN_TRIES: Duration = Duration::from_millis(2);
const WAITS_FOR_A_WRITER: Duration = Duration::from_secs(2);

pub(crate) fn tables(file: &Path, most: Duration) -> Result<Answer, Refusal> {
    let connection = opened(file, most)?;
    let mut names = connection
        .prepare(&format!("{NAMES} ORDER BY name LIMIT ?1"))
        .map_err(refused)?;
    let names = names
        .query_map([MOST_TABLES as i64 + 1], |row| row.get(0))
        .map_err(refused)?
        .map(|name| {
            Ok(TableName {
                schema: None,
                name: name?,
            })
        });
    let names: Result<Vec<_>, Error> = names.collect();
    Ok(listed(names.map_err(refused)?))
}

pub(crate) fn rows(
    file: &Path,
    asked: &Asked,
    from: usize,
    most: Duration,
) -> Result<Answer, Refusal> {
    let ends = clock::os::now() + most;
    let mut connection = opened(file, most)?;
    let table = match asked {
        Asked::Table { table, .. } => described(&connection, table).map_err(refused)?,
        Asked::Sql { .. } => None,
    };
    let (written, goes_on) = written(asked, Kind::Sqlite, table.as_ref(), from)?;
    connection.authorizer(Some(reads_alone)).map_err(refused)?;
    let mut statement = connection.prepare(&written.run).map_err(refused)?;
    if !statement.readonly() || statement.column_count() == 0 {
        return Err(Refusal::query("Only a query that reads can run here."));
    }
    let width = statement.column_count();
    let columns = match table {
        Some(table) => table.columns,
        None => statement.column_names().map(Column::named).collect(),
    };
    let mut part = Part::new(columns, written.shown, goes_on)?;
    let mut rows = statement.query([]).map_err(refused)?;
    while let Some(row) = rows.next().map_err(refused)? {
        if clock::os::now() >= ends {
            return Err(Refusal::TooSlow);
        }
        let fields: Result<Vec<Field>, Error> =
            (0..width).map(|at| Ok(shown(row.get_ref(at)?))).collect();
        if !part.takes(fields.map_err(refused)?) {
            break;
        }
    }
    Ok(part.answer())
}

pub(crate) fn copy(file: &Path, to: &Path, most: Duration) -> Result<Answer, Refusal> {
    let source = opened(file, most)?;
    source.execute_batch("BEGIN").map_err(not_copied)?;
    let number = |name: &str| source.pragma_query_value(None, name, |row| row.get::<_, i64>(0));
    let pages = number("page_count").map_err(not_copied)?;
    let bytes = pages.saturating_mul(number("page_size").map_err(not_copied)?);
    if bytes.unsigned_abs() > MOST_BYTES_OF_A_COPY {
        return Err(Refusal::TooLarge);
    }
    as_private_as(file, to).map_err(|error| match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Refusal::NoRoom,
        _ => Refusal::query(&error.to_string()),
    })?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let target = Connection::open_with_flags(to, flags).map_err(not_copied)?;
    copied_into(&source, target)
}

pub(crate) fn put_back(from: &Path, to: &Path, most: Duration) -> Result<Answer, Refusal> {
    let source = opened(from, most)?;
    if !is_its_own(to) {
        return Err(Refusal::Gone);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let target = Connection::open_with_flags(to, flags).map_err(not_copied)?;
    let ready = || -> Result<(), Error> {
        target.busy_timeout(WAITS_TO_COPY)?;
        target.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        target.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
        let size =
            |of: &Connection| of.pragma_query_value(None, "page_size", |row| row.get::<_, i64>(0));
        if size(&source)? != size(&target)? {
            target.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))?;
        }
        Ok(())
    };
    ready().map_err(|error| match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Refusal::Gone,
        _ => not_copied(error),
    })?;
    copied_into(&source, target)
}

fn copied_into(source: &Connection, mut target: Connection) -> Result<Answer, Refusal> {
    source.busy_timeout(Duration::ZERO).map_err(not_copied)?;
    target.busy_timeout(Duration::ZERO).map_err(not_copied)?;
    let backup = Backup::new(source, &mut target).map_err(not_copied)?;
    let ends = clock::os::now() + WAITS_TO_COPY;
    while backup.step(ALL_AT_ONCE).map_err(not_copied)? != StepResult::Done {
        if clock::os::now() >= ends {
            return Err(Refusal::InUse);
        }
        clock::os::sleep(BETWEEN_TRIES);
    }
    Ok(Answer::Copied)
}

fn is_its_own(file: &Path) -> bool {
    let is_own = |path: &OsStr| match symlink_metadata(path) {
        Ok(there) => there.is_file() && has_no_other_name(&there),
        Err(error) => error.kind() == ErrorKind::NotFound,
    };
    let beside = |ending: &&str| {
        let mut path = file.as_os_str().to_owned();
        path.push(ending);
        is_own(&path)
    };
    file.is_file() && is_own(file.as_os_str()) && BESIDE_SQLITE.iter().all(beside)
}

#[cfg(unix)]
fn has_no_other_name(there: &Metadata) -> bool {
    std::os::unix::fs::MetadataExt::nlink(there) == 1
}

#[cfg(not(unix))]
fn has_no_other_name(_there: &Metadata) -> bool {
    false
}

fn as_private_as(file: &Path, to: &Path) -> std::io::Result<()> {
    let rights = metadata(file)?.permissions();
    let made = OpenOptions::new().write(true).create_new(true).open(to)?;
    takes(&made, rights)
}

#[cfg(unix)]
fn takes(made: &File, mut rights: Permissions) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    const OWNER_WRITES: u32 = 0o600;
    rights.set_mode(rights.mode() | OWNER_WRITES);
    made.set_permissions(rights)
}

#[cfg(not(unix))]
fn takes(_made: &File, _rights: Permissions) -> std::io::Result<()> {
    Ok(())
}

fn not_copied(error: Error) -> Refusal {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Refusal::InUse,
        Some(ErrorCode::DiskFull) => Refusal::NoRoom,
        _ => refused(error),
    }
}

fn opened(file: &Path, most: Duration) -> Result<Connection, Refusal> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut connection = Connection::open_with_flags(file, flags).map_err(refused)?;
    let mut set = || -> Result<(), Error> {
        connection.busy_timeout(WAITS_FOR_A_WRITER)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
        connection.pragma_update(None, "hard_heap_limit", MOST_MEMORY)?;
        connection.set_limit(Limit::SQLITE_LIMIT_LENGTH, MOST_BYTES_IN_A_VALUE)?;
        let ends = clock::os::now() + most;
        connection.progress_handler(STEPS_BETWEEN_LOOKS, Some(move || clock::os::now() >= ends))
    };
    set().map_err(refused)?;
    Ok(connection)
}

fn reads_alone(asked: AuthContext<'_>) -> Authorization {
    match asked.action {
        AuthAction::Select | AuthAction::Read { .. } | AuthAction::Recursive => {
            Authorization::Allow
        }
        AuthAction::Pragma {
            pragma_name: "data_version",
            pragma_value: None,
        } => Authorization::Allow,
        AuthAction::Function { function_name } if function_name != "load_extension" => {
            Authorization::Allow
        }
        _ => Authorization::Deny,
    }
}

const NAMES: &str = "SELECT name FROM sqlite_schema
     WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'";

fn described(connection: &Connection, table: &str) -> Result<Option<Table>, Error> {
    let mut names = connection.prepare(&format!(
        "{NAMES} AND name = ?1 COLLATE NOCASE ORDER BY name <> ?1"
    ))?;
    let named: Option<String> = names.query_row([table], |row| row.get(0)).optional()?;
    let Some(name) = named else {
        return Ok(None);
    };
    let mut columns = connection.prepare(
        "SELECT c.name, c.type, c.pk, coalesce((
             SELECT s.name FROM sqlite_schema s
             WHERE s.type = 'table' AND s.name = f.\"table\" COLLATE NOCASE), f.\"table\"), coalesce(f.\"to\", (
             SELECT p.name FROM pragma_table_info(f.\"table\") p WHERE p.pk = 1))
         FROM pragma_table_xinfo(?1) c
         LEFT JOIN pragma_foreign_key_list(?1) f ON f.\"from\" = c.name AND (
             SELECT count(*) FROM pragma_foreign_key_list(?1) o WHERE o.id = f.id) = 1
         WHERE c.hidden <> 1
         GROUP BY c.cid ORDER BY c.cid",
    )?;
    let columns: Result<Vec<Column>, Error> = columns
        .query_map([&name], |row| {
            let points: Option<String> = row.get(3)?;
            let column: Option<String> = row.get(4)?;
            let kind: String = row.get(1)?;
            Ok(Column {
                name: row.get(0)?,
                kind: (!kind.is_empty()).then(|| kind.to_lowercase()),
                is_key: row.get::<_, i64>(2)? > 0,
                points_to: points.zip(column).map(|(table, column)| PointsTo {
                    schema: None,
                    table,
                    column,
                }),
            })
        })?
        .collect();
    Ok(Some(Table {
        name: TableName { schema: None, name },
        columns: columns?,
    }))
}

fn shown(value: ValueRef<'_>) -> Field {
    match value {
        ValueRef::Null => field(None),
        ValueRef::Integer(number) => field(Some(&number.to_string())),
        ValueRef::Real(number) => field(Some(&format!("{number:?}"))),
        ValueRef::Text(text) => {
            let most = text.len().min((MAX_CELL_CHARS + 1) * 4);
            field(Some(&String::from_utf8_lossy(&text[..most])))
        }
        ValueRef::Blob(bytes) => {
            let hex: String = bytes
                .iter()
                .take(MAX_CELL_CHARS / 2 + 1)
                .map(|byte| format!("{byte:02X}"))
                .collect();
            field(Some(&hex))
        }
    }
}

fn refused(error: Error) -> Refusal {
    match error.sqlite_error_code() {
        Some(ErrorCode::OperationInterrupted) => Refusal::TooSlow,
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Refusal::TooSlow,
        Some(ErrorCode::ReadOnly | ErrorCode::CannotOpen) => Refusal::Interrupted,
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => Refusal::Unreachable,
        Some(ErrorCode::OutOfMemory) => {
            Refusal::query("It needs more memory than a look may take. Ask for less.")
        }
        Some(ErrorCode::AuthorizationForStatementDenied) => {
            Refusal::query("Only a query that reads can run here.")
        }
        _ => match error {
            Error::SqlInputError { msg, .. } => Refusal::query(&msg),
            Error::SqliteFailure(_, Some(message)) => Refusal::query(&message),
            Error::MultipleStatement => Refusal::query("Only one query runs at a time."),
            other => Refusal::query(&other.to_string()),
        },
    }
}
