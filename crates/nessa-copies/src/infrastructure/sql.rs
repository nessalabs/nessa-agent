use super::told;
use crate::application::{asked_what, cause_text, CopiesStore};
use crate::domain::{
    AccountStanding, ByPerson, CopyEvent, Fact, Id, Item, KeptItem, LastStart, LeaveOut, Phase,
    Place, Refused, Standing, StoreProblem, There, Trouble,
};
use async_trait::async_trait;
use nessa_data::{params, Row, SqlError, SqlSchema, SqlStep, SqlStore, Tx};
use nessa_sync::publishing::application::{Cause, Changed, Facts, Record};
use nessa_telemetry::{Fact as Told, Run};
use std::sync::Arc;
use tokio::sync::Semaphore;

const MAX_BLOCKING: usize = 4;
const RECEIPTS_LAST_MS: u64 = 30 * 24 * 60 * 60 * 1000;
pub const DEFAULT_EVENTS_LIMIT: usize = 500;
pub const MAX_EVENTS_PAGE: usize = 1000;

const TO_SECOND: SqlStep = SqlStep {
    from: 1,
    sqlite: "DELETE FROM items WHERE left_out = 0;
UPDATE items SET there = 'no', says = NULL, trouble = NULL, tried = NULL, again = 0, leaving_for = NULL;
ALTER TABLE items ADD COLUMN held INTEGER NOT NULL DEFAULT 0 CHECK(held IN (0, 1));
ALTER TABLE items DROP COLUMN key_id;
UPDATE versions SET newest = newest + 1, forgotten = newest + 1;
DELETE FROM seen;
UPDATE standings SET phase = 'off', asked_at = NULL, start_request = NULL, run = NULL
WHERE phase = 'stopping';
UPDATE standings SET phase = 'starting', run = NULL,
    asked_at = 9007199254740991,
    start_request = 'request_' || lower(hex(randomblob(16)))
WHERE phase IN ('starting', 'on');
PRAGMA user_version = 2;",
    postgres: "DELETE FROM items WHERE left_out = 0;
UPDATE items SET there = 'no', says = NULL, trouble = NULL, tried = NULL, again = 0, leaving_for = NULL;
ALTER TABLE items ADD COLUMN held bigint NOT NULL DEFAULT 0 CHECK(held IN (0, 1));
ALTER TABLE items DROP COLUMN key_id;
UPDATE versions SET newest = newest + 1, forgotten = newest + 1;
DELETE FROM seen;
UPDATE standings SET phase = 'off', asked_at = NULL, start_request = NULL, run = NULL
WHERE phase = 'stopping';
UPDATE standings SET phase = 'starting', run = NULL,
    asked_at = 9007199254740991,
    start_request = 'request_' || replace(gen_random_uuid()::text, '-', '')
WHERE phase IN ('starting', 'on');",
};

const TO_THIRD: SqlStep = SqlStep {
    from: 2,
    sqlite: "PRAGMA user_version = 3;",
    postgres: "CREATE SEQUENCE IF NOT EXISTS events_seq_seq OWNED BY events.seq;
SELECT setval('events_seq_seq', COALESCE((SELECT MAX(seq) FROM events), 0) + 1, false);
ALTER TABLE events ALTER COLUMN seq SET DEFAULT nextval('events_seq_seq');",
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "cloud_copies",
    sqlite: "PRAGMA user_version = 3;
CREATE TABLE standings(
    account TEXT PRIMARY KEY,
    person TEXT,
    revision INTEGER NOT NULL,
    phase TEXT NOT NULL CHECK(phase IN ('off', 'starting', 'on', 'stopping')),
    asked_at INTEGER,
    run INTEGER,
    start_request TEXT,
    last_copied INTEGER,
    CHECK(asked_at IS NULL OR run IS NULL),
    CHECK((asked_at IS NULL) = (start_request IS NULL)));
CREATE TABLE versions(
    account TEXT PRIMARY KEY,
    newest INTEGER NOT NULL,
    forgotten INTEGER NOT NULL);
CREATE TABLE items(
    account TEXT NOT NULL,
    artifact TEXT NOT NULL,
    held INTEGER NOT NULL CHECK(held IN (0, 1)),
    there TEXT NOT NULL CHECK(there IN ('no', 'maybe', 'leaving')),
    says INTEGER,
    trouble TEXT CHECK(trouble IN ('failed', 'full', 'not_removed')),
    tried INTEGER,
    again INTEGER NOT NULL CHECK(again IN (0, 1)),
    left_out INTEGER NOT NULL CHECK(left_out IN (0, 1)),
    leaving_for TEXT CHECK(leaving_for IN ('left_out', 'artifact_gone')),
    version INTEGER NOT NULL,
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
    person text,
    revision bigint NOT NULL,
    phase text NOT NULL CHECK(phase IN ('off', 'starting', 'on', 'stopping')),
    asked_at bigint,
    run bigint,
    start_request text,
    last_copied bigint,
    CHECK(asked_at IS NULL OR run IS NULL),
    CHECK((asked_at IS NULL) = (start_request IS NULL)));
CREATE TABLE versions(
    account text PRIMARY KEY,
    newest bigint NOT NULL,
    forgotten bigint NOT NULL);
CREATE TABLE items(
    account text NOT NULL,
    artifact text COLLATE \"C\" NOT NULL,
    held bigint NOT NULL CHECK(held IN (0, 1)),
    there text NOT NULL CHECK(there IN ('no', 'maybe', 'leaving')),
    says bigint,
    trouble text CHECK(trouble IN ('failed', 'full', 'not_removed')),
    tried bigint,
    again bigint NOT NULL CHECK(again IN (0, 1)),
    left_out bigint NOT NULL CHECK(left_out IN (0, 1)),
    leaving_for text CHECK(leaving_for IN ('left_out', 'artifact_gone')),
    version bigint NOT NULL,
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
    seq bigserial PRIMARY KEY,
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
    steps: &[TO_SECOND, TO_THIRD],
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

fn read_id(text: &str) -> Result<Id, Failure> {
    Id::new(text).map_err(|_| corrupt("an unusable id"))
}

fn read_standing(row: &Row) -> Result<AccountStanding, Failure> {
    let asked = (row.get::<Option<u64>>(4)?, row.get::<Option<String>>(6)?);
    let start = match (asked, row.get::<Option<u64>>(5)?) {
        ((None, None), None) => LastStart::None,
        ((Some(asked_at_ms), Some(request)), None) => LastStart::Unanswered {
            request: read_id(&request)?,
            asked_at_ms,
        },
        ((None, None), Some(run)) => LastStart::Answered { run },
        _ => return Err(corrupt("a start that is neither asked nor answered")),
    };
    Ok(AccountStanding {
        standing: Standing {
            account: read_id(&row.get::<String>(0)?)?,
            version: row.get(2)?,
            owner: row.get(1)?,
            phase: read_phase(&row.get::<String>(3)?)?,
            start,
        },
        last_copied_at_ms: row.get(7)?,
    })
}

const ITEM_COLUMNS: &str = "artifact, there, says, trouble, tried, again, left_out, version, held";

fn read_item(row: &Row) -> Result<KeptItem, Failure> {
    let there = match row.get::<String>(1)?.as_str() {
        "no" => There::No,
        "maybe" => There::Maybe,
        "leaving" => There::Leaving,
        _ => return Err(corrupt("an unknown place")),
    };
    let trouble = match (row.get::<Option<String>>(3)?, row.get::<Option<u64>>(4)?) {
        (None, None) => None,
        (Some(kind), None) if kind == "not_removed" => Some(Trouble::NotRemoved),
        (Some(kind), Some(change)) => Some(match kind.as_str() {
            "failed" => Trouble::Failed { change },
            "full" => Trouble::Full { change },
            _ => return Err(corrupt("an unknown trouble")),
        }),
        _ => return Err(corrupt("a trouble without its change")),
    };
    Ok(KeptItem {
        item: Item {
            id: read_id(&row.get::<String>(0)?)?,
            version: row.get(7)?,
            held: row.get::<bool>(8)?.then_some(()),
            fact: Fact {
                there,
                says: row.get(2)?,
                trouble,
                again: row.get(5)?,
            },
        },
        left_out: row.get(6)?,
    })
}

fn fact_text(fact: &Fact) -> &'static str {
    match (fact.trouble, fact.there, fact.says) {
        (Some(Trouble::Failed { .. }), ..) => "failed",
        (Some(Trouble::Full { .. }), ..) => "full",
        (Some(Trouble::NotRemoved), ..) => "not_removed",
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

struct Because<'a> {
    by: Option<&'a ByPerson>,
    cause: &'a str,
    at_ms: u64,
}

fn record(tx: &mut dyn Tx, what: Became<'_>, why: Because<'_>) -> Result<(), Failure> {
    tx.execute(
        "INSERT INTO events(account, artifact, asked, was, became, cause,
             organization, principal, credential, at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            what.account,
            what.artifact,
            what.asked,
            what.was,
            what.became,
            why.cause,
            why.by.map(|person| person.organization.as_str()),
            why.by.map(|person| person.principal.as_str()),
            why.by.map(|person| person.credential.as_str()),
            why.at_ms
        ],
    )?;
    Ok(())
}

fn asked_before(
    tx: &mut dyn Tx,
    principal: &str,
    request: &str,
    what: &str,
) -> Result<bool, Failure> {
    let row = tx.query_opt(
        "SELECT what FROM receipts WHERE principal = ? AND request = ?",
        params![principal, request],
    )?;
    match row {
        None => Ok(false),
        Some(row) if row.get::<String>(0)? == what => Ok(true),
        Some(_) => Err(Failure(StoreProblem::RequestReused)),
    }
}

fn remember(
    tx: &mut dyn Tx,
    principal: &str,
    request: &str,
    what: &str,
    at_ms: u64,
) -> Result<(), Failure> {
    tx.execute(
        "DELETE FROM receipts WHERE at < ?",
        params![at_ms.saturating_sub(RECEIPTS_LAST_MS)],
    )?;
    tx.execute(
        "INSERT INTO receipts(principal, request, what, at) VALUES (?, ?, ?, ?)",
        params![principal, request, what, at_ms],
    )?;
    Ok(())
}

fn next_version(tx: &mut dyn Tx, account: &Id) -> Result<u64, Failure> {
    let row = tx.query_opt(
        "INSERT INTO versions(account, newest, forgotten) VALUES (?, 1, 0)
         ON CONFLICT(account) DO UPDATE SET newest = versions.newest + 1 RETURNING newest",
        params![account.as_str()],
    )?;
    let row = row.ok_or_else(|| corrupt("a version that was not counted"))?;
    Ok(row.get(0)?)
}

fn change_standing(
    tx: &mut dyn Tx,
    change: &Changed<Standing, ByPerson>,
    facts: Facts,
) -> Result<(u64, Option<Told>), Failure> {
    let (to, account) = (&change.to, change.to.account.as_str());
    let forgets = match facts {
        Facts::Keep => None,
        Facts::ForgetWhatTheySay => Some("says = NULL"),
        Facts::ForgetEntries => Some("there = 'no', says = NULL"),
    };
    let forgets = match forgets {
        Some(forgets) => Some((forgets, next_version(tx, &to.account)?)),
        None => None,
    };
    let asked = change.record.as_ref().and_then(|one| one.asked.as_ref());
    if let Some(asked) = asked {
        let (principal, request) = (&asked.by.principal, asked.request.as_str());
        let what = asked_what(asked);
        if asked_before(tx, principal, request, &what)? {
            return Err(MOVED);
        }
        remember(tx, principal, request, &what, change.at_ms)?;
    }
    let before = tx.query_opt(
        &format!("SELECT {STANDING_COLUMNS} FROM standings WHERE account = ?"),
        params![account],
    )?;
    let before = before.as_ref().map(read_standing).transpose()?;
    let before = before.map(|before| before.standing);
    if before.as_ref().map_or(0, |before| before.version) != change.before {
        return Err(MOVED);
    }
    let asked_at = match &to.start {
        LastStart::Unanswered { asked_at_ms, .. } => Some(*asked_at_ms),
        LastStart::None | LastStart::Answered { .. } => None,
    };
    let version = change.before + 1;
    let phase = phase_text(to.phase);
    let written = tx.execute(
        "INSERT INTO standings(account, person, revision, phase, asked_at, run, start_request)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(account) DO UPDATE SET person = excluded.person,
             revision = excluded.revision, phase = excluded.phase,
             asked_at = excluded.asked_at, run = excluded.run,
             start_request = excluded.start_request
         WHERE standings.revision = excluded.revision - 1",
        params![
            account,
            to.owner,
            version,
            phase,
            asked_at,
            to.run(),
            to.start_request().map(Id::as_str)
        ],
    )?;
    if written == 0 {
        return Err(MOVED);
    }
    if let Some((forgets, item_version)) = forgets {
        tx.execute(
            &format!(
                "UPDATE items SET {forgets}, trouble = NULL, tried = NULL, again = 0, version = ?
                 WHERE account = ?"
            ),
            params![item_version, account],
        )?;
    }
    let was = before.map_or("off", |before| phase_text(before.phase));
    let Some(because) = &change.record else {
        return Ok((version, None));
    };
    if was == phase && facts == Facts::Keep {
        return Ok((version, None));
    }
    let what = Became {
        account: Some(account),
        artifact: None,
        asked: None,
        was,
        became: phase,
    };
    let why = as_because(because, change.at_ms);
    let told = told::standing(to.phase, why.cause);
    record(tx, what, why)?;
    Ok((version, Some(told)))
}

fn as_because(record: &Record<ByPerson>, at_ms: u64) -> Because<'_> {
    Because {
        by: record.by.as_ref(),
        cause: cause_text(record.cause),
        at_ms,
    }
}

fn find_item(tx: &mut dyn Tx, account: &Id, artifact: &Id) -> Result<KeptItem, Failure> {
    let row = tx.query_opt(
        &format!("SELECT {ITEM_COLUMNS} FROM items WHERE account = ? AND artifact = ?"),
        params![account.as_str(), artifact.as_str()],
    )?;
    if let Some(row) = row {
        return read_item(&row);
    }
    let forgotten = tx.query_opt(
        "SELECT forgotten FROM versions WHERE account = ?",
        params![account.as_str()],
    )?;
    let version = forgotten.map(|row| row.get(0)).transpose()?;
    Ok(KeptItem {
        item: Item {
            version: version.unwrap_or_default(),
            ..Item::unknown(artifact.clone())
        },
        left_out: false,
    })
}

fn put_item(tx: &mut dyn Tx, account: &Id, kept: &KeptItem) -> Result<(), Failure> {
    let item = &kept.item;
    if item.is_empty() && !kept.left_out {
        tx.execute(
            "DELETE FROM items WHERE account = ? AND artifact = ?",
            params![account.as_str(), item.id.as_str()],
        )?;
        tx.execute(
            "UPDATE versions SET forgotten = ? WHERE account = ?",
            params![item.version, account.as_str()],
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
        Some(Trouble::NotRemoved) => (Some("not_removed"), None),
    };
    tx.execute(
        "INSERT INTO items(account, artifact, held, there, says, trouble, tried,
             again, left_out, version)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(account, artifact) DO UPDATE SET held = excluded.held,
             there = excluded.there, says = excluded.says, trouble = excluded.trouble,
             tried = excluded.tried, again = excluded.again, left_out = excluded.left_out,
             version = excluded.version",
        params![
            account.as_str(),
            item.id.as_str(),
            item.held.is_some(),
            there,
            item.fact.says,
            trouble,
            tried,
            item.fact.again,
            kept.left_out,
            item.version
        ],
    )?;
    Ok(())
}

fn why_it_leaves(tx: &mut dyn Tx, account: &Id, kept: &KeptItem) -> Result<String, Failure> {
    let now = if kept.left_out {
        "left_out"
    } else {
        cause_text(Cause::NotWanted)
    };
    if kept.item.fact.there != There::Leaving {
        return Ok(now.to_owned());
    }
    let row = tx.query_opt(
        "SELECT leaving_for FROM items WHERE account = ? AND artifact = ?",
        params![account.as_str(), kept.item.id.as_str()],
    )?;
    let began_for: Option<String> = row.map(|row| row.get(0)).transpose()?.flatten();
    Ok(began_for.unwrap_or_else(|| now.to_owned()))
}

fn write_item(
    tx: &mut dyn Tx,
    account: &Id,
    run: u64,
    change: &Changed<Item, ByPerson>,
) -> Result<(u64, Option<Told>), Failure> {
    let version = next_version(tx, account)?;
    let before = find_item(tx, account, &change.to.id)?;
    if before.item.version != change.before {
        return Err(MOVED);
    }
    let (says, said) = (change.to.fact.says, before.item.fact.says);
    let copied_at = (says.is_some() && says != said).then_some(change.at_ms);
    let held = tx.execute(
        "UPDATE standings SET last_copied = COALESCE(?, last_copied)
         WHERE account = ? AND phase = 'on' AND run = ?",
        params![copied_at, account.as_str(), run],
    )?;
    if held == 0 {
        return Err(MOVED);
    }
    let after = KeptItem {
        item: Item {
            version,
            ..change.to.clone()
        },
        left_out: before.left_out,
    };
    let began_for = why_it_leaves(tx, account, &before)?;
    put_item(tx, account, &after)?;
    if after.item.fact.there == There::Leaving {
        tx.execute(
            "UPDATE items SET leaving_for = ? WHERE account = ? AND artifact = ?",
            params![began_for, account.as_str(), after.item.id.as_str()],
        )?;
    }
    let artifact = &after.item.id;
    let Some(because) = &change.record else {
        let saved = copied_at.and(says);
        return Ok((version, saved.map(|says| told::saved(artifact, says))));
    };
    let what = Became {
        account: Some(account.as_str()),
        artifact: Some(artifact.as_str()),
        asked: None,
        was: fact_text(&before.item.fact),
        became: fact_text(&after.item.fact),
    };
    let mut why = as_because(because, change.at_ms);
    if because.cause == Cause::NotWanted {
        why.cause = &began_for;
    }
    let told = told::item(artifact, &after.item.fact, why.cause);
    record(tx, what, why)?;
    Ok((version, Some(told)))
}

fn leave_out(tx: &mut dyn Tx, wish: &LeaveOut) -> Result<((), Option<Told>), Failure> {
    let (principal, what) = (&wish.by.principal, wish.receipt());
    if asked_before(tx, principal, &wish.request, &what)? {
        return Ok(((), None));
    }
    remember(tx, principal, &wish.request, &what, wish.at_ms)?;
    let version = next_version(tx, &wish.account)?;
    let mut kept = find_item(tx, &wish.account, &wish.artifact)?;
    if kept.left_out == wish.left_out {
        return Ok(((), None));
    }
    let what = Became {
        account: Some(wish.account.as_str()),
        artifact: Some(wish.artifact.as_str()),
        asked: None,
        was: left_out_text(kept.left_out),
        became: left_out_text(wish.left_out),
    };
    let why = Because {
        by: Some(&wish.by),
        cause: "asked",
        at_ms: wish.at_ms,
    };
    record(tx, what, why)?;
    kept.left_out = wish.left_out;
    if kept.item.is_empty() {
        kept.item.version = version;
    }
    put_item(tx, &wish.account, &kept)?;
    Ok(((), Some(told::choice(wish))))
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
        nessa_telemetry::blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| unavailable(error.to_string()))?
        .map_err(|Failure(error)| error)
    }

    async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn Tx) -> Result<(T, Option<Told>), Failure> + Send + 'static,
    ) -> Result<T, StoreProblem> {
        self.run(move |store| {
            let (written, told) = store.write(work)?;
            if let Some(told) = told {
                Run::here().raise(told);
            }
            Ok(written)
        })
        .await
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
        change: Changed<Standing, ByPerson>,
        facts: Facts,
    ) -> Result<u64, StoreProblem> {
        self.write(move |tx| change_standing(tx, &change, facts))
            .await
    }

    async fn was_asked(
        &self,
        by: &ByPerson,
        request: &str,
        what: &str,
    ) -> Result<bool, StoreProblem> {
        let (principal, request) = (by.principal.clone(), request.to_owned());
        let what = what.to_owned();
        self.run(move |store| store.read(|tx| asked_before(tx, &principal, &request, &what)))
            .await
    }

    async fn item(&self, account: &Id, artifact: &Id) -> Result<KeptItem, StoreProblem> {
        let (account, artifact) = (account.clone(), artifact.clone());
        self.run(move |store| store.read(|tx| find_item(tx, &account, &artifact)))
            .await
    }

    async fn items(
        &self,
        account: &Id,
        after: Option<&Id>,
        most: usize,
    ) -> Result<Vec<KeptItem>, StoreProblem> {
        let account = account.clone();
        let after = after.map_or_else(String::new, |after| after.as_str().to_owned());
        self.run(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    &format!(
                        "SELECT {ITEM_COLUMNS} FROM items WHERE account = ? AND artifact > ?
                         ORDER BY artifact LIMIT ?"
                    ),
                    params![account.as_str(), after, most as u64],
                )?;
                rows.iter().map(read_item).collect()
            })
        })
        .await
    }

    async fn write_item(
        &self,
        account: &Id,
        run: u64,
        change: Changed<Item, ByPerson>,
    ) -> Result<u64, StoreProblem> {
        let account = account.clone();
        self.write(move |tx| write_item(tx, &account, run, &change))
            .await
    }

    async fn leave_out(&self, wish: LeaveOut) -> Result<(), StoreProblem> {
        self.write(move |tx| leave_out(tx, &wish)).await
    }

    async fn refused(&self, refused: Refused) -> Result<(), StoreProblem> {
        self.write(move |tx| {
            let (account, artifact) = (refused.account.as_deref(), refused.artifact.as_deref());
            let was = match (account, artifact) {
                (None, _) => "unknown".to_owned(),
                (Some(account), Some(artifact)) => {
                    let row = tx.query_opt(
                        "SELECT left_out FROM items WHERE account = ? AND artifact = ?",
                        params![account, artifact],
                    )?;
                    let is_left_out = row.map_or(Ok(false), |row| row.get(0))?;
                    left_out_text(is_left_out).to_owned()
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
            let why = Because {
                by: refused.by.as_ref(),
                cause: refused.cause,
                at_ms: refused.at_ms,
            };
            record(tx, what, why)?;
            Ok(((), Some(told::refused(&refused))))
        })
        .await
    }

    async fn seen(
        &self,
        account: &Id,
        gateway: &Id,
        artifacts: &[Id],
    ) -> Result<Vec<(Id, u64)>, StoreProblem> {
        let (account, gateway) = (account.clone(), gateway.clone());
        let artifacts = artifacts.to_vec();
        self.run(move |store| {
            store.read(|tx| {
                let mut found = Vec::with_capacity(artifacts.len());
                for artifact in artifacts {
                    let row = tx.query_opt(
                        "SELECT revision FROM seen
                         WHERE owner = ? AND gateway = ? AND artifact = ?",
                        params![account.as_str(), gateway.as_str(), artifact.as_str()],
                    )?;
                    if let Some(row) = row {
                        found.push((artifact, row.get(0)?));
                    }
                }
                Ok(found)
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
        self.events_page(account, 0, DEFAULT_EVENTS_LIMIT, false)
            .await
    }
}

impl SqlCopies {
    /// Reads a bounded page of copy events after `after_seq`.
    /// Unattributed (`account IS NULL`) refusal rows are excluded unless
    /// `include_unattributed_admin` is explicitly set to `true`.
    pub async fn events_page(
        &self,
        account: &str,
        after_seq: i64,
        limit: usize,
        include_unattributed_admin: bool,
    ) -> Result<Vec<CopyEvent>, StoreProblem> {
        let account = account.to_owned();
        let limit = limit.clamp(1, MAX_EVENTS_PAGE) as i64;
        self.run(move |store| {
            store.read(|tx| {
                let sql = if include_unattributed_admin {
                    "SELECT account, artifact, was, became, cause, principal, at, asked
                     FROM events
                     WHERE (account = ? OR account IS NULL) AND seq > ?
                     ORDER BY seq
                     LIMIT ?"
                } else {
                    "SELECT account, artifact, was, became, cause, principal, at, asked
                     FROM events
                     WHERE account = ? AND seq > ?
                     ORDER BY seq
                     LIMIT ?"
                };
                let rows = tx.query(sql, params![account, after_seq, limit])?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_data::{Epoch, SqlStore};

    #[tokio::test]
    async fn events_excludes_unattributed_rows_by_default_and_enforces_limit() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("copies");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = SqlStore::sqlite(&private.join("copies.db"), SCHEMA, Epoch::new(1).unwrap())
            .unwrap();
        let copies = SqlCopies::new(store.clone());

        store
            .write(|tx| {
                for i in 0..3u64 {
                    record(
                        tx,
                        Became {
                            account: Some("acct-a"),
                            artifact: None,
                            asked: Some("on"),
                            was: "off",
                            became: "starting",
                        },
                        Because {
                            by: None,
                            cause: "user",
                            at_ms: 1000 + i,
                        },
                    )
                    .map_err(|_| SqlError::Unavailable("record".into()))?;
                }
                record(
                    tx,
                    Became {
                        account: None,
                        artifact: None,
                        asked: Some("on"),
                        was: "off",
                        became: "off",
                    },
                    Because {
                        by: None,
                        cause: "not_connected",
                        at_ms: 2000,
                    },
                )
                .map_err(|_| SqlError::Unavailable("record".into()))?;
                Ok::<(), SqlError>(())
            })
            .unwrap();

        let default_events = copies.events("acct-a").await.unwrap();
        assert_eq!(default_events.len(), 3);
        assert!(default_events
            .iter()
            .all(|e| e.account.as_deref() == Some("acct-a")));

        let limited = copies.events_page("acct-a", 0, 2, false).await.unwrap();
        assert_eq!(limited.len(), 2);

        let admin_events = copies.events_page("acct-a", 0, 10, true).await.unwrap();
        assert_eq!(admin_events.len(), 4);
        assert!(admin_events.iter().any(|e| e.account.is_none()));
    }

    #[test]
    fn schema_has_v2_to_v3_step_for_postgres_events_sequence() {
        let step = SCHEMA
            .steps
            .iter()
            .find(|s| s.from == 2)
            .expect("SCHEMA must include a from: 2 migration step to v3");
        assert!(step.sqlite.contains("PRAGMA user_version = 3"));
        assert!(step
            .postgres
            .contains("CREATE SEQUENCE IF NOT EXISTS events_seq_seq OWNED BY events.seq"));
        assert!(step.postgres.contains("setval('events_seq_seq'"));
        assert!(step
            .postgres
            .contains("ALTER TABLE events ALTER COLUMN seq SET DEFAULT nextval('events_seq_seq')"));
    }
}
