use crate::application::CopiesStore;
use crate::domain::{
    AccountStanding, By, CopyEvent, CopyNote, CopyRequest, FactsChange, Item, Place, Refused,
    StandingChange, StoreProblem,
};
use async_trait::async_trait;
use nessa_copies_core::artifact::{CopyFact, There, Trouble};
use nessa_copies_core::standing::{LastStart, Phase, Standing};
use nessa_sql::{params, Row, SqlError, SqlSchema, SqlStore, Tx};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Semaphore;

const MAX_BLOCKING: usize = 4;
const RECEIPTS_LAST_MS: u64 = 30 * 24 * 60 * 60 * 1000;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "cloud_copies",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE standings(
    account TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    revision INTEGER NOT NULL,
    phase TEXT NOT NULL CHECK(phase IN ('off', 'starting', 'on', 'stopping')),
    asked_at INTEGER,
    run INTEGER,
    start_request TEXT NOT NULL,
    last_copied INTEGER,
    CHECK(asked_at IS NULL OR run IS NULL));
CREATE TABLE items(
    account TEXT NOT NULL,
    artifact TEXT NOT NULL,
    key_id TEXT,
    there TEXT NOT NULL CHECK(there IN ('no', 'maybe', 'leaving')),
    says INTEGER,
    trouble TEXT CHECK(trouble IN ('failed', 'full')),
    tried INTEGER,
    again INTEGER NOT NULL CHECK(again IN (0, 1)),
    left_out INTEGER NOT NULL CHECK(left_out IN (0, 1)),
    PRIMARY KEY(account, artifact));
CREATE TABLE receipts(
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    what TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY(principal, request));
CREATE INDEX receipts_by_age ON receipts(at);
CREATE TABLE seen(
    owner TEXT NOT NULL,
    gateway TEXT NOT NULL,
    artifact TEXT NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY(owner, gateway, artifact));
CREATE TABLE events(
    seq INTEGER PRIMARY KEY,
    account TEXT,
    artifact TEXT,
    asked TEXT,
    was TEXT NOT NULL,
    became TEXT NOT NULL,
    cause TEXT NOT NULL,
    organization TEXT,
    principal TEXT,
    credential TEXT,
    at INTEGER NOT NULL);
CREATE INDEX events_by_account ON events(account, seq);",
    postgres: "CREATE TABLE standings(
    account text PRIMARY KEY,
    person text NOT NULL,
    revision bigint NOT NULL,
    phase text NOT NULL CHECK(phase IN ('off', 'starting', 'on', 'stopping')),
    asked_at bigint,
    run bigint,
    start_request text NOT NULL,
    last_copied bigint,
    CHECK(asked_at IS NULL OR run IS NULL));
CREATE TABLE items(
    account text NOT NULL,
    artifact text COLLATE \"C\" NOT NULL,
    key_id text,
    there text NOT NULL CHECK(there IN ('no', 'maybe', 'leaving')),
    says bigint,
    trouble text CHECK(trouble IN ('failed', 'full')),
    tried bigint,
    again bigint NOT NULL CHECK(again IN (0, 1)),
    left_out bigint NOT NULL CHECK(left_out IN (0, 1)),
    PRIMARY KEY(account, artifact));
CREATE TABLE receipts(
    principal text NOT NULL,
    request text NOT NULL,
    what text NOT NULL,
    at bigint NOT NULL,
    PRIMARY KEY(principal, request));
CREATE INDEX receipts_by_age ON receipts(at);
CREATE TABLE seen(
    owner text NOT NULL,
    gateway text NOT NULL,
    artifact text NOT NULL,
    revision bigint NOT NULL,
    PRIMARY KEY(owner, gateway, artifact));
CREATE TABLE events(
    seq bigint PRIMARY KEY,
    account text,
    artifact text,
    asked text,
    was text NOT NULL,
    became text NOT NULL,
    cause text NOT NULL,
    organization text,
    principal text,
    credential text,
    at bigint NOT NULL);
CREATE INDEX events_by_account ON events(account, seq);",
};

#[derive(Clone)]
pub struct SqlCopies {
    store: SqlStore,
    blocking: Arc<Semaphore>,
}

struct Failure(StoreProblem);

impl From<SqlError> for Failure {
    fn from(error: SqlError) -> Self {
        Self(match error {
            SqlError::Conversion(detail) => StoreProblem::Corrupt(detail),
            other => StoreProblem::Unavailable(other.to_string()),
        })
    }
}

fn corrupt(what: &str) -> Failure {
    Failure(StoreProblem::Corrupt(format!("cloud copies: {what}")))
}

const MOVED: Failure = Failure(StoreProblem::Moved);

fn phase_text(phase: Phase) -> &'static str {
    match phase {
        Phase::Off => "off",
        Phase::Starting => "starting",
        Phase::On => "on",
        Phase::Stopping => "stopping",
    }
}

fn read_phase(text: &str) -> Result<Phase, Failure> {
    match text {
        "off" => Ok(Phase::Off),
        "starting" => Ok(Phase::Starting),
        "on" => Ok(Phase::On),
        "stopping" => Ok(Phase::Stopping),
        _ => Err(corrupt("an unknown phase")),
    }
}

const STANDING_COLUMNS: &str =
    "account, person, revision, phase, asked_at, run, start_request, last_copied";

fn read_standing(row: &Row) -> Result<AccountStanding, Failure> {
    let asked: Option<u64> = row.get(4)?;
    let start = match (asked, row.get::<Option<u64>>(5)?) {
        (None, None) => LastStart::None,
        (Some(asked_at_ms), None) => LastStart::Unanswered { asked_at_ms },
        (None, Some(run)) => LastStart::Answered { run },
        (Some(_), Some(_)) => return Err(corrupt("a start both asked and answered")),
    };
    Ok(AccountStanding {
        account: row.get(0)?,
        person: row.get(1)?,
        revision: row.get(2)?,
        standing: Standing {
            phase: read_phase(&row.get::<String>(3)?)?,
            start,
        },
        start_request: row.get(6)?,
        last_copied_at_ms: row.get(7)?,
    })
}

const ITEM_COLUMNS: &str = "artifact, key_id, there, says, trouble, tried, again, left_out";

fn read_item(row: &Row) -> Result<Item, Failure> {
    let there = match row.get::<String>(2)?.as_str() {
        "no" => There::No,
        "maybe" => There::Maybe,
        "leaving" => There::Leaving,
        _ => return Err(corrupt("an unknown place")),
    };
    let trouble = match (row.get::<Option<String>>(4)?, row.get::<Option<u64>>(5)?) {
        (None, None) => None,
        (Some(kind), Some(change)) => Some(match kind.as_str() {
            "failed" => Trouble::Failed { change },
            "full" => Trouble::Full { change },
            _ => return Err(corrupt("an unknown trouble")),
        }),
        _ => return Err(corrupt("a trouble without its change")),
    };
    Ok(Item {
        artifact: row.get(0)?,
        key: row.get(1)?,
        fact: CopyFact {
            there,
            says: row.get(3)?,
            trouble,
            again: row.get(6)?,
        },
        left_out: row.get(7)?,
    })
}

fn fact_text(fact: &CopyFact) -> &'static str {
    match (fact.trouble, fact.there, fact.says) {
        (Some(Trouble::Failed { .. }), ..) => "failed",
        (Some(Trouble::Full { .. }), ..) => "full",
        (None, There::No, _) => "only_here",
        (None, There::Leaving, _) => "leaving",
        (None, There::Maybe, Some(_)) => "copied",
        (None, There::Maybe, None) => "waiting",
    }
}

fn left_out_text(left_out: bool) -> &'static str {
    if left_out {
        "left_out"
    } else {
        "included"
    }
}

struct Became<'a> {
    account: Option<&'a str>,
    artifact: Option<&'a str>,
    asked: Option<&'a str>,
    was: &'a str,
    became: &'a str,
}

fn record(tx: &mut dyn Tx, what: Became<'_>, note: &CopyNote) -> Result<(), Failure> {
    let person = match &note.by {
        By::Person(person) => Some(person),
        By::Gateway => None,
    };
    tx.execute(
        "INSERT INTO events(seq, account, artifact, asked, was, became, cause,
             organization, principal, credential, at)
         VALUES ((SELECT COALESCE(MAX(seq), 0) + 1 FROM events), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            what.account,
            what.artifact,
            what.asked,
            what.was,
            what.became,
            note.cause.text(),
            person.map(|person| person.organization.as_str()),
            person.map(|person| person.principal.as_str()),
            person.map(|person| person.credential.as_str()),
            note.at_ms
        ],
    )?;
    Ok(())
}

fn asked_before(tx: &mut dyn Tx, request: &CopyRequest) -> Result<bool, Failure> {
    let row = tx.query_opt(
        "SELECT what FROM receipts WHERE principal = ? AND request = ?",
        params![request.principal, request.request],
    )?;
    match row {
        None => Ok(false),
        Some(row) if row.get::<String>(0)? == request.what => Ok(true),
        Some(_) => Err(Failure(StoreProblem::RequestReused)),
    }
}

fn remember(tx: &mut dyn Tx, request: &CopyRequest, at_ms: u64) -> Result<(), Failure> {
    tx.execute(
        "DELETE FROM receipts WHERE at < ?",
        params![at_ms.saturating_sub(RECEIPTS_LAST_MS)],
    )?;
    tx.execute(
        "INSERT INTO receipts(principal, request, what, at) VALUES (?, ?, ?, ?)",
        params![request.principal, request.request, request.what, at_ms],
    )?;
    Ok(())
}

fn change_standing(tx: &mut dyn Tx, change: &StandingChange) -> Result<AccountStanding, Failure> {
    let to = &change.to;
    if let Some(request) = &change.request {
        if asked_before(tx, request)? {
            return Err(MOVED);
        }
        remember(tx, request, change.note.at_ms)?;
    }
    let before = tx.query_opt(
        &format!("SELECT {STANDING_COLUMNS} FROM standings WHERE account = ?"),
        params![to.account],
    )?;
    let before = before.as_ref().map(read_standing).transpose()?;
    if before.as_ref().map_or(0, |before| before.revision) != to.revision {
        return Err(MOVED);
    }
    let (asked_at, run) = match to.standing.start {
        LastStart::None => (None, None),
        LastStart::Unanswered { asked_at_ms } => (Some(asked_at_ms), None),
        LastStart::Answered { run } => (None, Some(run)),
    };
    let after = AccountStanding {
        revision: to.revision + 1,
        ..to.clone()
    };
    let phase = phase_text(to.standing.phase);
    let written = tx.execute(
        "INSERT INTO standings(account, person, revision, phase, asked_at, run,
             start_request, last_copied) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(account) DO UPDATE SET person = excluded.person,
             revision = excluded.revision, phase = excluded.phase,
             asked_at = excluded.asked_at, run = excluded.run,
             start_request = excluded.start_request
         WHERE standings.revision = excluded.revision - 1",
        params![
            after.account,
            after.person,
            after.revision,
            phase,
            asked_at,
            run,
            after.start_request,
            after.last_copied_at_ms
        ],
    )?;
    if written == 0 {
        return Err(MOVED);
    }
    match change.facts {
        FactsChange::Keep => {}
        FactsChange::ForgetWhatTheySay => {
            tx.execute(
                "UPDATE items SET says = NULL, trouble = NULL, tried = NULL, again = 0 WHERE account = ?",
                params![to.account],
            )?;
        }
        FactsChange::ForgetCopies => {
            tx.execute(
                "UPDATE items SET there = 'no', says = NULL, trouble = NULL, tried = NULL, again = 0
                 WHERE account = ?",
                params![to.account],
            )?;
        }
    }
    let was = before.map_or("off", |before| phase_text(before.standing.phase));
    if was == phase && change.facts == FactsChange::Keep {
        return Ok(after);
    }
    let what = Became {
        account: Some(&to.account),
        artifact: None,
        asked: None,
        was,
        became: phase,
    };
    record(tx, what, &change.note)?;
    Ok(after)
}

fn find_item(tx: &mut dyn Tx, account: &str, artifact: &str) -> Result<Item, Failure> {
    let row = tx.query_opt(
        &format!("SELECT {ITEM_COLUMNS} FROM items WHERE account = ? AND artifact = ?"),
        params![account, artifact],
    )?;
    row.as_ref()
        .map_or_else(|| Ok(Item::new(artifact)), read_item)
}

fn put_item(tx: &mut dyn Tx, account: &str, item: &Item) -> Result<(), Failure> {
    if *item == Item::new(&item.artifact) {
        tx.execute(
            "DELETE FROM items WHERE account = ? AND artifact = ?",
            params![account, item.artifact],
        )?;
        return Ok(());
    }
    let there = match item.fact.there {
        There::No => "no",
        There::Maybe => "maybe",
        There::Leaving => "leaving",
    };
    let (trouble, tried) = match item.fact.trouble {
        None => (None, None),
        Some(Trouble::Failed { change }) => (Some("failed"), Some(change)),
        Some(Trouble::Full { change }) => (Some("full"), Some(change)),
    };
    tx.execute(
        "INSERT INTO items(account, artifact, key_id, there, says, trouble, tried,
             again, left_out)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(account, artifact) DO UPDATE SET key_id = excluded.key_id,
             there = excluded.there, says = excluded.says, trouble = excluded.trouble,
             tried = excluded.tried, again = excluded.again, left_out = excluded.left_out",
        params![
            account,
            item.artifact,
            item.key,
            there,
            item.fact.says,
            trouble,
            tried,
            item.fact.again,
            item.left_out
        ],
    )?;
    Ok(())
}

impl SqlCopies {
    pub fn new(store: SqlStore) -> Self {
        Self {
            store,
            blocking: Arc::new(Semaphore::new(MAX_BLOCKING)),
        }
    }

    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, StoreProblem> {
        let unavailable = |detail: String| StoreProblem::Unavailable(detail);
        let permit = self.blocking.clone().acquire_owned().await;
        let permit = permit.map_err(|error| unavailable(error.to_string()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| unavailable(error.to_string()))?
        .map_err(|Failure(error)| error)
    }
}

#[async_trait]
impl CopiesStore for SqlCopies {
    async fn standings(&self) -> Result<Vec<AccountStanding>, StoreProblem> {
        self.run(|store| {
            store.read(|tx| {
                let sql = format!("SELECT {STANDING_COLUMNS} FROM standings ORDER BY account");
                tx.query(&sql, params![])?
                    .iter()
                    .map(read_standing)
                    .collect()
            })
        })
        .await
    }

    async fn change_standing(
        &self,
        change: StandingChange,
    ) -> Result<AccountStanding, StoreProblem> {
        self.run(move |store| store.write(|tx| change_standing(tx, &change)))
            .await
    }

    async fn was_asked(&self, request: &CopyRequest) -> Result<bool, StoreProblem> {
        let request = request.clone();
        self.run(move |store| store.read(|tx| asked_before(tx, &request)))
            .await
    }

    async fn item(&self, account: &str, artifact: &str) -> Result<Item, StoreProblem> {
        let (account, artifact) = (account.to_owned(), artifact.to_owned());
        self.run(move |store| store.read(|tx| find_item(tx, &account, &artifact)))
            .await
    }

    async fn items(
        &self,
        account: &str,
        after: Option<&str>,
        most: usize,
    ) -> Result<Vec<Item>, StoreProblem> {
        let account = account.to_owned();
        let after = after.unwrap_or_default().to_owned();
        self.run(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    &format!(
                        "SELECT {ITEM_COLUMNS} FROM items WHERE account = ? AND artifact > ?
                         ORDER BY artifact LIMIT ?"
                    ),
                    params![account, after, most as u64],
                )?;
                rows.iter().map(read_item).collect()
            })
        })
        .await
    }

    async fn write_item(
        &self,
        account: &str,
        run: u64,
        item: &Item,
        copied_at_ms: Option<u64>,
        note: Option<CopyNote>,
    ) -> Result<(), StoreProblem> {
        let (account, item) = (account.to_owned(), item.clone());
        self.run(move |store| {
            store.write(|tx| {
                let held = tx.execute(
                    "UPDATE standings SET last_copied = COALESCE(?, last_copied)
                     WHERE account = ? AND phase = 'on' AND run = ?",
                    params![copied_at_ms, account, run],
                )?;
                if held == 0 {
                    return Err(MOVED);
                }
                let before = find_item(tx, &account, &item.artifact)?;
                let item = Item {
                    left_out: before.left_out,
                    ..item
                };
                put_item(tx, &account, &item)?;
                let Some(note) = note else { return Ok(()) };
                let what = Became {
                    account: Some(&account),
                    artifact: Some(&item.artifact),
                    asked: None,
                    was: fact_text(&before.fact),
                    became: fact_text(&item.fact),
                };
                record(tx, what, &note)
            })
        })
        .await
    }

    async fn leave_out(
        &self,
        account: &str,
        artifact: &str,
        left_out: bool,
        note: CopyNote,
        request: CopyRequest,
    ) -> Result<(), StoreProblem> {
        let (account, artifact) = (account.to_owned(), artifact.to_owned());
        self.run(move |store| {
            store.write(|tx| {
                if asked_before(tx, &request)? {
                    return Ok(());
                }
                remember(tx, &request, note.at_ms)?;
                let before = find_item(tx, &account, &artifact)?;
                if before.left_out == left_out {
                    return Ok(());
                }
                let what = Became {
                    account: Some(&account),
                    artifact: Some(&artifact),
                    asked: None,
                    was: left_out_text(before.left_out),
                    became: left_out_text(left_out),
                };
                record(tx, what, &note)?;
                put_item(tx, &account, &Item { left_out, ..before })
            })
        })
        .await
    }

    async fn refused(&self, refused: Refused) -> Result<(), StoreProblem> {
        self.run(move |store| {
            store.write(|tx| {
                let (account, artifact) = (refused.account.as_deref(), refused.artifact.as_deref());
                let was = match (account, artifact) {
                    (None, _) => "unknown".to_owned(),
                    (Some(account), Some(artifact)) => {
                        left_out_text(find_item(tx, account, artifact)?.left_out).to_owned()
                    }
                    (Some(account), None) => {
                        let row = tx.query_opt(
                            "SELECT phase FROM standings WHERE account = ?",
                            params![account],
                        )?;
                        row.map_or_else(|| Ok("off".to_owned()), |row| row.get(0))?
                    }
                };
                let what = Became {
                    account,
                    artifact,
                    asked: refused.asked,
                    was: &was,
                    became: &was,
                };
                record(tx, what, &refused.note)
            })
        })
        .await
    }

    async fn seen(&self, place: &Place) -> Result<Option<u64>, StoreProblem> {
        let place = place.clone();
        self.run(move |store| {
            store.read(|tx| {
                let row = tx.query_opt(
                    "SELECT revision FROM seen WHERE owner = ? AND gateway = ? AND artifact = ?",
                    params![place.owner, place.gateway, place.artifact],
                )?;
                Ok(row.map(|row| row.get(0)).transpose()?)
            })
        })
        .await
    }

    async fn made(
        &self,
        place: &Place,
        revision: u64,
        instead_of: Option<u64>,
    ) -> Result<(), StoreProblem> {
        let instead_of = instead_of.unwrap_or_default();
        let place = place.clone();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO seen(owner, gateway, artifact, revision) VALUES (?, ?, ?, ?)
                     ON CONFLICT(owner, gateway, artifact) DO UPDATE
                         SET revision = excluded.revision
                         WHERE seen.revision <= excluded.revision OR seen.revision = ?",
                    params![
                        place.owner,
                        place.gateway,
                        place.artifact,
                        revision,
                        instead_of
                    ],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn newest_seen(
        &self,
        owner: &str,
        gateway: &str,
    ) -> Result<HashMap<String, u64>, StoreProblem> {
        let (owner, gateway) = (owner.to_owned(), gateway.to_owned());
        self.run(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    "SELECT artifact, revision FROM seen WHERE owner = ? AND gateway = ?",
                    params![owner, gateway],
                )?;
                rows.iter()
                    .map(|row| Ok((row.get(0)?, row.get(1)?)))
                    .collect()
            })
        })
        .await
    }

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem> {
        let place = place.clone();
        self.run(move |store| {
            store.write(|tx| {
                let written = tx.execute(
                    "INSERT INTO seen(owner, gateway, artifact, revision) VALUES (?, ?, ?, ?)
                     ON CONFLICT(owner, gateway, artifact) DO UPDATE
                         SET revision = excluded.revision
                         WHERE seen.revision <= excluded.revision",
                    params![place.owner, place.gateway, place.artifact, revision],
                )?;
                Ok(written > 0)
            })
        })
        .await
    }

    async fn events(&self, account: &str) -> Result<Vec<CopyEvent>, StoreProblem> {
        let account = account.to_owned();
        self.run(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    "SELECT account, artifact, was, became, cause, principal, at, asked
                     FROM events WHERE account = ? OR account IS NULL ORDER BY seq",
                    params![account],
                )?;
                rows.iter()
                    .map(|row| {
                        Ok(CopyEvent {
                            account: row.get(0)?,
                            artifact: row.get(1)?,
                            before: row.get(2)?,
                            after: row.get(3)?,
                            cause: row.get(4)?,
                            principal: row.get(5)?,
                            at_ms: row.get(6)?,
                            asked: row.get(7)?,
                        })
                    })
                    .collect()
            })
        })
        .await
    }
}
