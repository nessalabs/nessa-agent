#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod cedar;
mod rows;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use async_trait::async_trait;
use nessa_data::local::{
    open,
    rusqlite::{Connection, TransactionBehavior},
    OpenError, Schema,
};
use nessa_timer::clock;

use nessa_definitions::application::{
    Asked, Asker, By, ChangeProblem, Decides, Decision, DefinitionStore, Done, Listed, Made, Page,
    Saved, StoreProblem,
};
use nessa_definitions::domain::{DefinitionId, Kind, Name, Owner};

pub use cedar::CedarDefinitionPolicy;

use rows::{unavailable, Asking};

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SqlDefinitions {
    connection: Arc<Mutex<Connection>>,
}

fn now_ms() -> i64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

impl SqlDefinitions {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn with<Out: Send + 'static>(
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

fn change(
    connection: &mut Connection,
    asking: &Asking,
    decides: Decides,
) -> Result<Done, ChangeProblem> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    if let Some(done) = rows::repeated(&transaction, asking)? {
        return done;
    }
    let kept = rows::kept(&transaction, &asking.owner, &asking.id)?;
    let count = rows::count(&transaction, &asking.owner)?;
    let change = decides(kept.as_ref(), count)?;
    let before = kept.map(|kept| kept.versions);
    let at = now_ms();
    if before != Some(change.after) {
        rows::set(&transaction, asking, change.after, at)?;
    }
    if let Some(new) = &change.add {
        rows::add(&transaction, asking, change.version, new, at)?;
    }
    rows::note(&transaction, asking, before, &change, at)?;
    transaction.commit().map_err(unavailable)?;
    Ok(Done {
        versions: change.after,
        version: change.version,
    })
}

#[async_trait]
impl DefinitionStore for SqlDefinitions {
    async fn decided(
        &self,
        owner: &Owner,
        asker: &Asker,
        decision: &Decision,
    ) -> Result<(), StoreProblem> {
        let (owner, asker, decision) = (owner.clone(), asker.clone(), decision.clone());
        self.with(move |connection| rows::decided(connection, &owner, &asker, &decision, now_ms()))
            .await
    }

    async fn list(
        &self,
        owner: &Owner,
        kind: Kind,
        after: Option<&Name>,
        most: usize,
    ) -> Result<Page<Listed>, StoreProblem> {
        let (owner, after) = (owner.clone(), after.cloned());
        self.with(move |connection| rows::list(connection, &owner, kind, after.as_ref(), most))
            .await
    }

    async fn one(&self, owner: &Owner, id: &DefinitionId) -> Result<Option<Listed>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        self.with(move |connection| rows::one(connection, &owner, &id))
            .await
    }

    async fn version(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        version: u32,
    ) -> Result<Option<Saved>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        self.with(move |connection| rows::version(connection, &owner, &id, version))
            .await
    }

    async fn versions(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Page<Made>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        self.with(move |connection| rows::versions(connection, &owner, &id, before, most))
            .await
    }

    async fn change(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        asked: Asked,
        digest: String,
        decides: Decides,
    ) -> Result<Done, ChangeProblem> {
        let asking = Asking {
            owner: owner.clone(),
            id: id.clone(),
            by: by.clone(),
            asked,
            digest,
        };
        let connection = self.connection.clone();
        let changed = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            change(&mut connection, &asking, decides)
        });
        changed.await.map_err(unavailable)?
    }
}
