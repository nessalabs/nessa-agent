#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use nessa_data::local::{
    open,
    rusqlite::{self, params, Connection, OptionalExtension, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use nessa_messages::{NotKept, NotSent, Order, Orders, Outcome, Standing, Stood};

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SentMessages {
    connection: Arc<Mutex<Connection>>,
    going: Arc<Going>,
}

type Going = Mutex<HashSet<String>>;

fn of(going: &Going) -> MutexGuard<'_, HashSet<String>> {
    going.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Ends {
    going: Arc<Going>,
    id: String,
}

impl Drop for Ends {
    fn drop(&mut self) {
        of(&self.going).remove(&self.id);
    }
}

fn lost(error: impl ToString) -> NotKept {
    NotKept(error.to_string())
}

fn time(now: u64) -> Result<i64, rusqlite::Error> {
    i64::try_from(now).map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))
}

fn told(outcome: &Outcome) -> (&'static str, Option<String>) {
    match outcome {
        Outcome::Sent => ("sent", None),
        Outcome::Unknown => ("unknown", None),
        Outcome::NotSent(why) => {
            let why = match why {
                NotSent::NotOnThisComputer => "not_on_this_computer",
                NotSent::WaitsForTheirYes => "waits_for_their_yes",
                NotSent::NotAllowed => "not_allowed",
                NotSent::Failed(words) => words,
            };
            ("not_sent", Some(why.to_owned()))
        }
    }
}

impl SentMessages {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            going: Arc::default(),
        })
    }

    async fn write<Out: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<Out> + Send + 'static,
    ) -> Result<Out, NotKept> {
        let connection = Arc::clone(&self.connection);
        let written = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let out = work(&transaction)?;
            transaction.commit()?;
            Ok(out)
        });
        written
            .await
            .map_err(lost)?
            .map_err(|error: rusqlite::Error| lost(error))
    }
}

struct Before {
    words: String,
    ended: Option<String>,
}

fn latest(on: &Connection, request: &str) -> rusqlite::Result<Option<Before>> {
    on.query_row(
        "SELECT words, ended FROM sends
         WHERE request = ?1 ORDER BY number DESC LIMIT 1",
        [request],
        |row| {
            Ok(Before {
                words: row.get(0)?,
                ended: row.get(1)?,
            })
        },
    )
    .optional()
}

#[async_trait]
impl Orders for SentMessages {
    async fn begin(&self, order: &Order, now: u64) -> Result<Standing, NotKept> {
        let order = order.clone();
        let going = Arc::clone(&self.going);
        self.write(move |on| {
            if let Some(before) = latest(on, &order.id)? {
                match before.ended.as_deref() {
                    Some("not_sent") => {}
                    Some("sent") => {
                        return Ok(Standing::Sent {
                            words: before.words,
                        })
                    }
                    _ => return Ok(Standing::Unknown),
                }
            }
            on.execute(
                "INSERT INTO sends (who, chat, request, address, words, asked_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    order.who,
                    order.chat,
                    order.id,
                    order.to,
                    order.text,
                    time(now)?
                ],
            )?;
            of(&going).insert(order.id);
            Ok(Standing::Go)
        })
        .await
    }

    async fn stood(&self, id: &str, text: &str) -> Result<Stood, NotKept> {
        let going = Arc::clone(&self.going);
        let (id, words) = (id.to_owned(), text.to_owned());
        self.write(move |on| {
            Ok(match latest(on, &id)? {
                None => Stood::NotOut,
                Some(before) => match before.ended.as_deref() {
                    None if of(&going).contains(&id) => Stood::Going,
                    Some("not_sent") => Stood::NotOut,
                    Some("sent") => Stood::Out {
                        these_words: before.words == words,
                    },
                    _ => Stood::Unknown,
                },
            })
        })
        .await
    }

    async fn ended(&self, order: &Order, outcome: &Outcome, now: u64) -> Result<(), NotKept> {
        let (order, (ended, why)) = (order.clone(), told(outcome));
        let ends = Ends {
            going: Arc::clone(&self.going),
            id: order.id.clone(),
        };
        self.write(move |on| {
            let _ends = ends;
            on.execute(
                "UPDATE sends SET ended = ?2, why = ?3, ended_ms = ?4
                 WHERE request = ?1 AND ended IS NULL",
                params![order.id, ended, why, time(now)?],
            )
            .map(|_| ())
        })
        .await
    }

    async fn forget(&self, chat: &str) -> Result<(), NotKept> {
        let chat = chat.to_owned();
        self.write(move |on| {
            on.execute("DELETE FROM sends WHERE chat = ?1", [chat])
                .map(|_| ())
        })
        .await
    }
}
