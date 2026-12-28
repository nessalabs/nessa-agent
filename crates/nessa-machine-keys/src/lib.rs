#![cfg(unix)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::collections::BTreeSet;

use async_trait::async_trait;
use nessa_data::{params, SqlError, SqlSchema, SqlStore, ToSql, Tx};
use workspace_sdk::{
    domain::machines::{MachineError, MachineKey},
    ports::IRetiredKeys,
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "machine-keys",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE retired_machine_keys(
    machine_key TEXT PRIMARY KEY) WITHOUT ROWID;",
    postgres: "CREATE TABLE retired_machine_keys(
    machine_key text PRIMARY KEY);",
    steps: &[],
};

const ASKED_AT_ONCE: usize = 500;

#[derive(Clone)]
pub struct SqlRetiredKeys {
    store: SqlStore,
}

impl SqlRetiredKeys {
    pub fn new(store: SqlStore) -> Self {
        Self { store }
    }

    async fn on_store<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, SqlError> + Send + 'static,
    ) -> Result<T, MachineError> {
        let store = self.store.clone();
        match nessa_telemetry::blocking(move || work(&store)).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(error)) => {
                tracing::warn!(%error, "the record of given-up machine keys did not answer");
                Err(MachineError::Records)
            }
            Err(error) => {
                tracing::error!(%error, "asking the record of given-up machine keys ended early");
                Err(MachineError::Records)
            }
        }
    }
}

#[async_trait]
impl IRetiredKeys for SqlRetiredKeys {
    async fn retire(&self, key: &MachineKey) -> Result<(), MachineError> {
        let key = key.as_str().to_owned();
        self.on_store(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO retired_machine_keys(machine_key) VALUES(?1)
                     ON CONFLICT(machine_key) DO NOTHING",
                    params![key],
                )
                .map(|_| ())
            })
        })
        .await
    }

    async fn retired(&self, keys: &[MachineKey]) -> Result<BTreeSet<MachineKey>, MachineError> {
        let asked: Vec<String> = keys.iter().map(|key| key.as_str().to_owned()).collect();
        let found = self
            .on_store(move |store| store.write(|tx| among(tx, &asked)))
            .await?;
        Ok(keys
            .iter()
            .filter(|key| found.contains(key.as_str()))
            .cloned()
            .collect())
    }
}

fn among(tx: &mut dyn Tx, asked: &[String]) -> Result<BTreeSet<String>, SqlError> {
    let mut found = BTreeSet::new();
    for part in asked.chunks(ASKED_AT_ONCE) {
        let places: Vec<String> = (1..=part.len()).map(|place| format!("?{place}")).collect();
        let values: Vec<&dyn ToSql> = part.iter().map(|key| key as &dyn ToSql).collect();
        let rows = tx.query(
            &format!(
                "SELECT machine_key FROM retired_machine_keys WHERE machine_key IN ({})",
                places.join(", ")
            ),
            &values,
        )?;
        for row in &rows {
            found.insert(row.get(0)?);
        }
    }
    Ok(found)
}
