use crate::part::{field, listed, Part};
use crate::{Answer, Asked, Column, PointsTo, Refusal, TableName, MOST_TABLES};
use futures_util::TryStreamExt;
use nessa_databases_core::{Address, Kind, Place};
use nessa_databases_talk::{written, Table};
use std::error::Error as _;
use std::future::Future;
use std::pin::pin;
use std::time::Duration;
use tokio_postgres::config::SslMode;
use tokio_postgres::error::SqlState;
use tokio_postgres::tls::NoTlsStream;
use tokio_postgres::{Client, Config, Connection, Error, NoTls, SimpleQueryMessage, Socket};

const WAITS_FOR_A_CONNECTION: Duration = Duration::from_secs(3);

pub(crate) fn tables(address: &Address, most: Duration) -> Result<Answer, Refusal> {
    alone(async {
        let client = connected(address, most).await?;
        let sql = format!("SELECT n.nspname::text, c.relname::text {TABLES} {ORDER} LIMIT $1");
        let most = MOST_TABLES as i64 + 1;
        let rows = client.query(&sql, &[&most]).await.map_err(refused)?;
        let named = rows.iter().map(|row| TableName {
            schema: row.get(0),
            name: row.get(1),
        });
        Ok(listed(named.collect()))
    })
}

pub(crate) fn rows(
    address: &Address,
    asked: &Asked,
    from: usize,
    most: Duration,
) -> Result<Answer, Refusal> {
    alone(async {
        let client = connected(address, most).await?;
        let table = match asked {
            Asked::Table { schema, table, .. } => {
                described(&client, schema.as_deref(), table).await?
            }
            Asked::Sql { .. } => None,
        };
        let (written, goes_on) = written(asked, Kind::Postgres, table.as_ref(), from)?;
        let prepared = client.prepare(&written.run).await.map_err(refused)?;
        let columns = match table {
            Some(table) => table.columns,
            None => prepared.columns().iter().map(answered).collect(),
        };
        let mut part = Part::new(columns, written.shown, goes_on)?;
        let messages = client
            .simple_query_raw(&written.run)
            .await
            .map_err(refused)?;
        let mut messages = pin!(messages);
        while let Some(message) = messages.try_next().await.map_err(refused)? {
            let SimpleQueryMessage::Row(row) = message else {
                continue;
            };
            let fields = (0..row.len()).map(|at| field(row.get(at))).collect();
            if !part.takes(fields) {
                break;
            }
        }
        Ok(part.answer())
    })
}

pub(super) fn alone<T>(work: impl Future<Output = Result<T, Refusal>>) -> Result<T, Refusal> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Refusal::Unreachable)?
        .block_on(work)
}

pub(super) async fn plainly_connected(address: &Address) -> Result<Client, Refusal> {
    let hosts = match &address.place {
        Place::Socket(path) => vec![path.clone()],
        Place::Loopback(number) => vec![number.to_string()],
        Place::Localhost => vec!["127.0.0.1".into(), "::1".into()],
        Place::Elsewhere(_) => return Err(Refusal::Elsewhere),
    };
    let mut answered = Err(Refusal::Unreachable);
    for host in hosts {
        answered = connected_at(&host, address).await;
        if !matches!(answered, Err(Refusal::Unreachable)) {
            break;
        }
    }
    let (client, connection) = answered?;
    tokio::spawn(connection);
    Ok(client)
}

async fn connected(address: &Address, most: Duration) -> Result<Client, Refusal> {
    let client = plainly_connected(address).await?;
    let _ = client
        .batch_execute("SET client_connection_check_interval = '1s'")
        .await;
    client
        .batch_execute(&format!(
            "SET standard_conforming_strings = on;
             SET client_encoding = 'UTF8';
             SET lock_timeout = '2s';
             SET statement_timeout = {};
             BEGIN TRANSACTION READ ONLY",
            most.as_millis()
        ))
        .await
        .map_err(refused)?;
    Ok(client)
}

async fn connected_at(
    host: &str,
    address: &Address,
) -> Result<(Client, Connection<Socket, NoTlsStream>), Refusal> {
    let mut config = Config::new();
    config
        .host(host)
        .port(address.port)
        .dbname(&address.name)
        .application_name("Nessa")
        .ssl_mode(SslMode::Disable)
        .connect_timeout(WAITS_FOR_A_CONNECTION);
    if let Some(user) = &address.user {
        config.user(user);
    }
    if let Some(password) = &address.password {
        config.password(password);
    }
    let connected = config.connect(NoTls).await;
    connected.map_err(|error| not_connected(&error, address))
}

fn answered(column: &tokio_postgres::Column) -> Column {
    Column {
        kind: Some(column.type_().name().into()),
        ..Column::named(column.name())
    }
}

async fn described(
    client: &Client,
    schema: Option<&str>,
    table: &str,
) -> Result<Option<Table>, Refusal> {
    let of = client
        .query_opt(
            &format!(
                "SELECT c.oid, n.nspname::text {TABLES}
                 AND ($1::text IS NULL OR n.nspname = $1) AND c.relname = $2 {ORDER} LIMIT 1"
            ),
            &[&schema, &table],
        )
        .await
        .map_err(refused)?;
    let Some(of) = of else {
        return Ok(None);
    };
    let id: u32 = of.get(0);
    let columns = client.query(COLUMNS, &[&id]).await.map_err(refused)?;
    let columns = columns.iter().map(|row| {
        let points: Option<String> = row.get(4);
        Column {
            name: row.get(0),
            kind: row.get(1),
            is_key: row.get(2),
            points_to: points.map(|table| PointsTo {
                schema: row.get(3),
                table,
                column: row.get(5),
            }),
        }
    });
    Ok(Some(Table {
        name: TableName {
            schema: of.get(1),
            name: table.into(),
        },
        columns: columns.collect(),
    }))
}

const TABLES: &str = "
    FROM pg_catalog.pg_class c
    JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
    WHERE c.relkind IN ('r', 'p', 'v', 'm', 'f') AND NOT c.relispartition
      AND n.nspname NOT IN ('pg_catalog', 'information_schema') AND n.nspname !~ '^pg_t'
      AND pg_catalog.has_table_privilege(c.oid, 'SELECT')";
const ORDER: &str =
    "ORDER BY n.nspname <> coalesce(current_schema(), 'public'), n.nspname, c.relname";
const COLUMNS: &str = "
    SELECT a.attname::text, format_type(a.atttypid, a.atttypmod),
           coalesce(a.attnum = ANY (k.conkey), false),
           fn.nspname::text, fc.relname::text, fa.attname::text
    FROM pg_catalog.pg_attribute a
    LEFT JOIN pg_catalog.pg_constraint k ON k.conrelid = a.attrelid AND k.contype = 'p'
    LEFT JOIN LATERAL (
        SELECT f.confrelid, f.confkey FROM pg_catalog.pg_constraint f
        WHERE f.conrelid = a.attrelid AND f.contype = 'f' AND f.conkey = ARRAY[a.attnum]
        ORDER BY f.oid LIMIT 1
    ) f ON true
    LEFT JOIN pg_catalog.pg_class fc ON fc.oid = f.confrelid
    LEFT JOIN pg_catalog.pg_namespace fn ON fn.oid = fc.relnamespace
    LEFT JOIN pg_catalog.pg_attribute fa ON fa.attrelid = f.confrelid AND fa.attnum = f.confkey[1]
    WHERE a.attrelid = $1 AND a.attnum > 0 AND NOT a.attisdropped
    ORDER BY a.attnum";

pub(super) fn not_connected(error: &Error, address: &Address) -> Refusal {
    let is_no_way_there = error.is_closed()
        || error
            .source()
            .is_some_and(|source| source.is::<std::io::Error>());
    match error.code() {
        Some(code)
            if [
                &SqlState::INVALID_PASSWORD,
                &SqlState::INVALID_AUTHORIZATION_SPECIFICATION,
            ]
            .contains(&code) =>
        {
            Refusal::SignIn
        }
        Some(code) if *code == SqlState::INVALID_CATALOG_NAME => Refusal::Gone,
        None if !is_no_way_there && address.password.is_none() => Refusal::SignIn,
        _ => Refusal::Unreachable,
    }
}

pub(super) fn refused(error: Error) -> Refusal {
    match error.as_db_error() {
        Some(told) if *told.code() == SqlState::QUERY_CANCELED => Refusal::TooSlow,
        Some(told) if *told.code() == SqlState::LOCK_NOT_AVAILABLE => Refusal::TooSlow,
        Some(told) => Refusal::query(told.message()),
        None => Refusal::Unreachable,
    }
}
