use crate::part::{field, Part};
use crate::talk::written;
use crate::{Answer, Asked, Column, PointsTo, Refusal, Table};
use futures_util::TryStreamExt;
use nessa_databases_core::{Address, Kind, Place};
use std::future::Future;
use std::pin::pin;
use std::time::Duration;
use tokio_postgres::config::SslMode;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, Config, Error, NoTls, SimpleQueryMessage};

const WAITS_FOR_A_CONNECTION: Duration = Duration::from_secs(3);
const MOST_COLUMNS: i64 = 5_000;

pub(crate) fn tables(address: &Address, most: Duration) -> Result<Answer, Refusal> {
    alone(async {
        let client = connected(address, most).await?;
        let tables = catalogue(&client, None).await?;
        Ok(Answer::Tables { tables })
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
            Asked::Table { schema, table, .. } => catalogue(&client, Some((schema, table)))
                .await?
                .into_iter()
                .next(),
            Asked::Sql { .. } => None,
        };
        let (written, goes_on) = written(asked, Kind::Postgres, table.as_ref(), from)?;
        let prepared = client.prepare(&written.run).await.map_err(refused)?;
        let columns: Vec<String> = prepared
            .columns()
            .iter()
            .map(|column| column.name().into())
            .collect();
        let mut part = Part::new(columns, written.shown, goes_on);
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

fn alone<T>(work: impl Future<Output = Result<T, Refusal>>) -> Result<T, Refusal> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Refusal::Unreachable)?
        .block_on(work)
}

async fn connected(address: &Address, most: Duration) -> Result<Client, Refusal> {
    let mut config = Config::new();
    match &address.place {
        Place::Socket(path) => config.host_path(path),
        Place::Loopback(number) => config.host(number.to_string()),
        Place::Localhost => config.host("127.0.0.1").port(address.port).host("::1"),
        Place::Elsewhere(_) => return Err(Refusal::Elsewhere),
    };
    config
        .port(address.port)
        .user(address.user.clone().unwrap_or_else(who_runs_this))
        .dbname(address.name())
        .application_name("Nessa")
        .ssl_mode(SslMode::Disable)
        .connect_timeout(WAITS_FOR_A_CONNECTION);
    if let Some(password) = &address.password {
        config.password(password);
    }
    let (client, connection) = config.connect(NoTls).await.map_err(not_connected)?;
    tokio::spawn(connection);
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

fn who_runs_this() -> String {
    std::env::var("USER").unwrap_or_else(|_| "postgres".into())
}

async fn catalogue(
    client: &Client,
    only: Option<(&Option<String>, &String)>,
) -> Result<Vec<Table>, Refusal> {
    let schema = only.and_then(|(schema, _)| schema.as_deref());
    let table = only.map(|(_, table)| table.as_str());
    let rows = client
        .query(CATALOGUE, &[&schema, &table, &MOST_COLUMNS])
        .await
        .map_err(refused)?;
    let mut tables: Vec<Table> = Vec::new();
    for row in rows {
        let schema: String = row.get(0);
        let name: String = row.get(1);
        let points: Option<String> = row.get(6);
        let column = Column {
            name: row.get(2),
            kind: row.get(3),
            is_key: row.get(4),
            points_to: points.map(|table| PointsTo {
                schema: row.get(5),
                table,
                column: row.get(7),
            }),
        };
        match tables.last_mut() {
            Some(last) if last.name == name && last.schema.as_ref() == Some(&schema) => {
                last.columns.push(column);
            }
            _ => tables.push(Table {
                schema: Some(schema),
                name,
                columns: vec![column],
            }),
        }
    }
    Ok(tables)
}

const CATALOGUE: &str = "
    SELECT n.nspname::text, c.relname::text, a.attname::text,
           format_type(a.atttypid, a.atttypmod),
           coalesce(a.attnum = ANY (k.conkey), false),
           fn.nspname::text, fc.relname::text, fa.attname::text
    FROM pg_catalog.pg_class c
    JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
    JOIN pg_catalog.pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
    LEFT JOIN pg_catalog.pg_constraint k ON k.conrelid = c.oid AND k.contype = 'p'
    LEFT JOIN LATERAL (
        SELECT f.confrelid, f.confkey FROM pg_catalog.pg_constraint f
        WHERE f.conrelid = c.oid AND f.contype = 'f' AND f.conkey = ARRAY[a.attnum]
        ORDER BY f.oid LIMIT 1
    ) f ON true
    LEFT JOIN pg_catalog.pg_class fc ON fc.oid = f.confrelid
    LEFT JOIN pg_catalog.pg_namespace fn ON fn.oid = fc.relnamespace
    LEFT JOIN pg_catalog.pg_attribute fa ON fa.attrelid = f.confrelid AND fa.attnum = f.confkey[1]
    WHERE c.relkind IN ('r', 'p', 'v', 'm', 'f') AND NOT c.relispartition
      AND n.nspname NOT IN ('pg_catalog', 'information_schema') AND n.nspname !~ '^pg_t'
      AND ($1::text IS NULL OR n.nspname = $1) AND ($2::text IS NULL OR c.relname = $2)
      AND pg_catalog.has_table_privilege(c.oid, 'SELECT')
    ORDER BY n.nspname <> coalesce(current_schema(), 'public'), 1, 2, a.attnum
    LIMIT $3";

fn not_connected(error: Error) -> Refusal {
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
        _ if error.to_string().contains("password") => Refusal::SignIn,
        _ => Refusal::Unreachable,
    }
}

fn refused(error: Error) -> Refusal {
    match error.as_db_error() {
        Some(told) if *told.code() == SqlState::QUERY_CANCELED => Refusal::TooSlow,
        Some(told) if *told.code() == SqlState::LOCK_NOT_AVAILABLE => Refusal::TooSlow,
        Some(told) if told.message().contains("multiple commands") => {
            Refusal::query("Only one query runs at a time.")
        }
        Some(told) => Refusal::query(told.message()),
        None => Refusal::Unreachable,
    }
}
