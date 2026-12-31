use super::programs::Programs;
use super::server::{alone, not_connected, plainly_connected, refused};
use super::server_tools::carried;
use crate::{Answer, Refusal};
use nessa_databases_core::{name_while_made, Address};
use nessa_databases_talk::MOST_BYTES_OF_A_COPY;
use std::time::Duration;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, Error};

const EVERY_SERVER_HAS: &str = "postgres";
const ENDS_CONNECTIONS_ITSELF: i32 = 130_000;

pub(crate) fn copy(
    programs: &impl Programs,
    address: &Address,
    name: &str,
    may_replace: bool,
    most: Duration,
) -> Result<Answer, Refusal> {
    let (theirs, aside) = name_while_made(name).ok_or(Refusal::NotUnderstood)?;
    if theirs != address.name {
        return Err(Refusal::NotUnderstood);
    }
    alone(async {
        let client = changing(address, most).await?;
        if !may_replace && is_there(&client, name).await? {
            return Err(Refusal::InUse);
        }
        let bytes: i64 = number(&client, "pg_database_size(current_database())").await?;
        if bytes.unsigned_abs() > MOST_BYTES_OF_A_COPY {
            return Err(Refusal::TooLarge);
        }
        drops(&client, &aside).await?;
        let made =
            nessa_timer::clock::timeout(most, made(programs, &client, address, &aside, most)).await;
        let named = async {
            made.unwrap_or(Err(Refusal::TooSlow))?;
            if may_replace {
                drops(&client, name).await?;
            }
            let renames = format!(
                "ALTER DATABASE {} RENAME TO {}",
                quoted(&aside),
                quoted(name)
            );
            client.batch_execute(&renames).await.map_err(changes)
        };
        if let Err(refusal) = named.await {
            let _ = drops(&client, &aside).await;
            return Err(refusal);
        }
        Ok(Answer::Copied)
    })
}

pub(crate) fn drop(address: &Address, name: &str, most: Duration) -> Result<Answer, Refusal> {
    let (_, aside) = name_while_made(name).ok_or(Refusal::NotUnderstood)?;
    if name == address.name || aside == address.name {
        return Err(Refusal::NotUnderstood);
    }
    alone(async {
        let client = match changing(address, most).await {
            Err(Refusal::Gone) => {
                let other = Address {
                    name: EVERY_SERVER_HAS.into(),
                    ..address.clone()
                };
                changing(&other, most).await?
            }
            other => other?,
        };
        let aside = drops(&client, &aside).await?;
        let was_there = drops(&client, name).await? || aside;
        Ok(Answer::Dropped { was_there })
    })
}

async fn made(
    programs: &impl Programs,
    client: &Client,
    address: &Address,
    aside: &str,
    most: Duration,
) -> Result<(), Refusal> {
    let others = "count(*) FROM pg_stat_activity
        WHERE datname = current_database() AND pid <> pg_backend_pid()";
    let to = quoted(aside);
    if number(client, others).await? == 0 {
        let from = quoted(&address.name);
        let copies = format!("CREATE DATABASE {to} TEMPLATE {from}");
        match client.batch_execute(&copies).await {
            Ok(()) => return Ok(()),
            Err(error) if is_worth_another_way(&error) => {}
            Err(error) => return Err(changes(error)),
        }
    }
    let kind = "SELECT pg_encoding_to_char(encoding), datcollate::text, datctype::text
        FROM pg_database WHERE datname = current_database()";
    let kind = client.query_one(kind, &[]).await.map_err(refused)?;
    let said = |at: usize| format!("'{}'", kind.get::<_, String>(at).replace('\'', "''"));
    let empty = format!(
        "CREATE DATABASE {to} TEMPLATE template0 ENCODING {} LC_COLLATE {} LC_CTYPE {}",
        said(0),
        said(1),
        said(2),
    );
    client.batch_execute(&empty).await.map_err(changes)?;
    let version = number(client, "current_setting('server_version_num')::bigint").await?;
    carried(programs, address, aside, version / 10_000, most).await
}

fn is_worth_another_way(error: &Error) -> bool {
    let ways = [&SqlState::OBJECT_IN_USE, &SqlState::INSUFFICIENT_PRIVILEGE];
    error.code().is_some_and(|code| ways.contains(&code))
}

fn changes(error: Error) -> Refusal {
    match error.code() {
        Some(code) if *code == SqlState::INSUFFICIENT_PRIVILEGE => Refusal::NotAllowed,
        Some(code) if *code == SqlState::DISK_FULL => Refusal::NoRoom,
        Some(code) if *code == SqlState::DUPLICATE_DATABASE => Refusal::InUse,
        _ => refused(error),
    }
}

async fn number(client: &Client, what: &str) -> Result<i64, Refusal> {
    let row = client.query_one(&format!("SELECT {what}"), &[]).await;
    Ok(row.map_err(refused)?.get(0))
}

async fn is_there(client: &Client, name: &str) -> Result<bool, Refusal> {
    let there = "SELECT 1 FROM pg_database WHERE datname = $1";
    let there = client.query_opt(there, &[&name]).await;
    Ok(there.map_err(refused)?.is_some())
}

async fn drops(client: &Client, name: &str) -> Result<bool, Refusal> {
    if !is_there(client, name).await? {
        return Ok(false);
    }
    let version = number(client, "current_setting('server_version_num')::bigint").await?;
    let force = match version >= i64::from(ENDS_CONNECTIONS_ITSELF) {
        true => " WITH (FORCE)",
        false => {
            let ends = "SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity
                WHERE datname = $1";
            client.query_one(ends, &[&name]).await.map_err(refused)?;
            ""
        }
    };
    let drops = format!("DROP DATABASE IF EXISTS {}{force}", quoted(name));
    client.batch_execute(&drops).await.map_err(changes)?;
    Ok(true)
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

async fn changing(address: &Address, most: Duration) -> Result<Client, Refusal> {
    let client = plainly_connected(address).await?;
    let ready = format!(
        "SET client_encoding = 'UTF8'; SET statement_timeout = {}",
        most.as_millis()
    );
    let ready = client.batch_execute(&ready).await;
    ready.map_err(|error| not_connected(&error, address))?;
    Ok(client)
}
