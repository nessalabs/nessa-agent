#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod alarms;
mod rows;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

pub use alarms::GatewayAlarms;

use async_trait::async_trait;
use nessa_data::local::{
    open,
    rusqlite::{Connection, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use nessa_view_timers::application::{
    By, Cause, ChangeProblem, Decides, Kept, NewTimer, StoreProblem, TimerId, TimerStore,
};
use nessa_view_timers::domain::{Control, Timer};

use rows::{unavailable, Change};

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SqlViewTimers {
    connection: Arc<Mutex<Connection>>,
}

impl SqlViewTimers {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn write<Out, Problem>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<Out, Problem> + Send + 'static,
    ) -> Result<Out, Problem>
    where
        Out: Send + 'static,
        Problem: From<StoreProblem> + Send + 'static,
    {
        let connection = self.connection.clone();
        let written = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            let out = work(&transaction)?;
            transaction.commit().map_err(unavailable)?;
            Ok(out)
        });
        written
            .await
            .map_err(|problem| Problem::from(unavailable(problem)))?
    }

    async fn read<Out: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection) -> Result<Out, StoreProblem> + Send + 'static,
    ) -> Result<Out, StoreProblem> {
        let connection = self.connection.clone();
        let read = nessa_telemetry::blocking(move || {
            work(&connection.lock().unwrap_or_else(PoisonError::into_inner))
        });
        read.await.map_err(unavailable)?
    }
}

fn moved(
    transaction: &Transaction<'_>,
    kept: Kept,
    timer: Timer,
    change: &Change<'_>,
) -> Result<Kept, StoreProblem> {
    rows::note(transaction, &kept, Some(&timer), change)?;
    rows::set(transaction, &kept.id, &timer)?;
    Ok(Kept { timer, ..kept })
}

fn removed(
    transaction: &Transaction<'_>,
    kept: &Kept,
    change: &Change<'_>,
) -> Result<(), StoreProblem> {
    rows::note(transaction, kept, None, change)?;
    rows::remove(transaction, &kept.id)
}

#[async_trait]
impl TimerStore for SqlViewTimers {
    async fn start(&self, new: NewTimer, by: By, now: u64) -> Result<Kept, StoreProblem> {
        self.write(move |transaction| {
            if let Some(kept) = rows::one(transaction, &new.id)? {
                return Ok(kept);
            }
            let kept = Kept {
                timer: Timer::start(new.length, now),
                id: new.id,
                label: new.label,
            };
            rows::add(transaction, &kept)?;
            let change = Change::by(Cause::Started, &by, now);
            rows::noted(transaction, &kept, None, Some(&kept.timer), &change)?;
            Ok(kept)
        })
        .await
    }

    async fn press(
        &self,
        id: &TimerId,
        control: Control,
        by: By,
        now: u64,
        decides: Decides,
    ) -> Result<Kept, ChangeProblem> {
        let id = id.clone();
        self.write(move |transaction| {
            let kept = rows::one(transaction, &id)?.ok_or(ChangeProblem::NotFound)?;
            let cause = Cause::Pressed(control);
            if let Some(before) = rows::cause_of(transaction, &id, &by)? {
                return if before == rows::named(cause) {
                    Ok(kept)
                } else {
                    Err(ChangeProblem::RequestReused)
                };
            }
            let timer = decides(&kept.timer)?;
            if timer == kept.timer {
                return Ok(kept);
            }
            let change = Change::by(cause, &by, now);
            Ok(moved(transaction, kept, timer, &change)?)
        })
        .await
    }

    async fn take_due(&self, id: &TimerId, now: u64) -> Result<Option<Kept>, StoreProblem> {
        let id = id.clone();
        self.write(move |transaction| {
            let Some(kept) = rows::one(transaction, &id)? else {
                return Ok(None);
            };
            let Some((timer, _)) = kept.timer.came_due(now) else {
                return Ok(None);
            };
            let change = Change::by_itself(Cause::CameDue, now);
            moved(transaction, kept, timer, &change).map(Some)
        })
        .await
    }

    async fn chat_went_on(&self, chat: &str, said_at: u64, by: By) -> Result<bool, StoreProblem> {
        let chat = chat.to_owned();
        self.write(move |transaction| {
            let mut any = false;
            for kept in rows::of_chat(transaction, &chat)? {
                let timer = kept.timer.chat_went_on(said_at);
                if timer != kept.timer {
                    let change = Change::by(Cause::ChatWentOn, &by, said_at);
                    moved(transaction, kept, timer, &change)?;
                    any = true;
                }
            }
            Ok(any)
        })
        .await
    }

    async fn take_away(&self, id: &TimerId, now: u64) -> Result<(), StoreProblem> {
        let id = id.clone();
        self.write(move |transaction| match rows::one(transaction, &id)? {
            Some(kept) => removed(
                transaction,
                &kept,
                &Change::by_itself(Cause::ViewRefused, now),
            ),
            None => Ok(()),
        })
        .await
    }

    async fn erase_chat(&self, chat: &str, by: By, now: u64) -> Result<Vec<TimerId>, StoreProblem> {
        let chat = chat.to_owned();
        self.write(move |transaction| {
            let mut ids = Vec::new();
            for kept in rows::of_chat(transaction, &chat)? {
                removed(
                    transaction,
                    &kept,
                    &Change::by(Cause::ChatDeleted, &by, now),
                )?;
                ids.push(kept.id);
            }
            rows::remove_chat(transaction, &chat)?;
            Ok(ids)
        })
        .await
    }

    async fn one(&self, id: &TimerId) -> Result<Option<Kept>, StoreProblem> {
        let id = id.clone();
        self.read(move |connection| rows::one(connection, &id))
            .await
    }

    async fn of_chat(&self, chat: &str) -> Result<Vec<Kept>, StoreProblem> {
        let chat = chat.to_owned();
        self.read(move |connection| rows::of_chat(connection, &chat))
            .await
    }

    async fn running(&self) -> Result<Vec<Kept>, StoreProblem> {
        self.read(rows::running).await
    }

    async fn rung(&self, since: u64) -> Result<Vec<Kept>, StoreProblem> {
        self.read(move |connection| rows::rung(connection, since))
            .await
    }
}
