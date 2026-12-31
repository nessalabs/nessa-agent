#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod cedar;
mod rows;
mod turns;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use async_trait::async_trait;
use nessa_data::local::{
    open,
    rusqlite::{Connection, Transaction, TransactionBehavior},
    OpenError, Schema, Upgrade,
};
use nessa_timer::clock;

use nessa_definitions::application::{
    Asked, Asker, By, ChangeProblem, Decides, Decision, DefinitionStore, Definitions, Done, Kept,
    KeptTurn, Listed, Made, Numbers, Page, Saved, StoreProblem, Turn, TurnStore, TurnsAsked, Used,
};
use nessa_definitions::domain::{DefinitionId, Exact, Kind, Name, Owner, Versions};

pub use cedar::CedarDefinitionPolicy;

use rows::{unavailable, Asking};

const SCHEMA: &str = include_str!("schema.sql");
const UPGRADES: [Upgrade; 2] = [
    Upgrade::new(1, include_str!("schema_from_1.sql")),
    Upgrade::new(2, include_str!("schema_from_2.sql")),
];

#[derive(Clone)]
pub struct SqlDefinitions {
    connection: Arc<Mutex<Connection>>,
}

pub fn opened(file: &Path) -> Option<Arc<Definitions>> {
    let Ok(policy) = CedarDefinitionPolicy::new() else {
        tracing::error!("saved agents and skills are off this run: their policy could not be read");
        return None;
    };
    match SqlDefinitions::open(file) {
        Ok(store) => Some(Definitions::new(
            Arc::new(store.clone()),
            Arc::new(store),
            Arc::new(policy),
        )),
        Err(error) => {
            tracing::error!(
                ?error,
                "saved agents and skills are off this run: the store could not be opened"
            );
            None
        }
    }
}

fn now_ms() -> i64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

impl SqlDefinitions {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?.with_upgrades(&UPGRADES)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn write(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreProblem> + Send + 'static,
    ) -> Result<(), StoreProblem> {
        let connection = self.connection.clone();
        let written = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            work(&transaction)?;
            transaction.commit().map_err(unavailable)
        });
        written.await.map_err(unavailable)?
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
    let at = now_ms();
    let same = |kept: &Kept| kept.versions == change.after && kept.look == change.look;
    if !kept.as_ref().is_some_and(same) {
        rows::set(&transaction, asking, &change, at)?;
    }
    if let Some(new) = &change.add {
        rows::add(&transaction, asking, change.version, new, at)?;
    }
    rows::note(&transaction, asking, kept.as_ref(), &change, at)?;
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

    async fn one(
        &self,
        owner: &Owner,
        id: &DefinitionId,
    ) -> Result<Option<Versions>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        let kept = self.with(move |connection| rows::kept(connection, &owner, &id));
        Ok(kept.await?.map(|kept| kept.versions))
    }

    async fn listed(
        &self,
        owner: &Owner,
        id: &DefinitionId,
    ) -> Result<Option<Listed>, StoreProblem> {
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

    async fn has_files(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        digest: &str,
    ) -> Result<bool, StoreProblem> {
        let (owner, id, digest) = (owner.clone(), id.clone(), digest.to_owned());
        self.with(move |connection| rows::has_files(connection, &owner, &id, &digest))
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

#[async_trait]
impl TurnStore for SqlDefinitions {
    async fn ended(&self, owner: &Owner, used: Used, turn: Turn) -> Result<(), StoreProblem> {
        let owner = owner.clone();
        self.write(move |transaction| turns::ended(transaction, &owner, &used, &turn))
            .await
    }

    async fn loaded(&self, chat: &str, turn: &str, skill: &Exact) -> Result<(), StoreProblem> {
        let (chat, turn, skill) = (chat.to_owned(), turn.to_owned(), skill.clone());
        self.write(move |transaction| turns::loaded(transaction, &chat, &turn, &skill))
            .await
    }

    async fn numbers(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Page<Numbers>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        self.with(move |connection| turns::numbers(connection, &owner, &id, before, most))
            .await
    }

    async fn turns(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        asked: TurnsAsked,
    ) -> Result<Page<KeptTurn>, StoreProblem> {
        let (owner, id) = (owner.clone(), id.clone());
        self.with(move |connection| turns::turns(connection, &owner, &id, asked))
            .await
    }
}
