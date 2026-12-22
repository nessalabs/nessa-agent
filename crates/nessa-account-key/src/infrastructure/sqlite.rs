use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use fs2::FileExt;
use nessa_cloud_sealing::{Entropy, Halves};
use nessa_local_database::rusqlite::{
    params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
};
use nessa_local_database::{open_encrypted, DatabaseKey, Schema};
use nessa_vault::application::Vault;
use nessa_vault::domain::{EntryName, Failure as VaultFailure};
use zeroize::Zeroizing;

use super::kept_row::{from_row, to_row};
use crate::application::{
    KeptStore, KeySeen, KeysSeen, KnownPerson, PeopleStore, SeenKey, StoreProblem, Trust,
};
use crate::domain::{Kept, KnownKey};

const KEY_ENTRY: &str = "nessa-cloud.account-key";
const MOST_PEOPLE: i64 = 10_000;

#[derive(Clone)]
pub struct EncryptedStore {
    path: PathBuf,
    vault: Arc<Vault>,
    entropy: Arc<dyn Entropy>,
}

fn unavailable<Problem>(_: Problem) -> StoreProblem {
    StoreProblem::Unavailable
}

pub(super) fn vault_problem(problem: VaultFailure) -> StoreProblem {
    match problem {
        VaultFailure::Locked | VaultFailure::SessionClosed => StoreProblem::Locked,
        _ => StoreProblem::Unavailable,
    }
}

fn remove_if_there(path: &Path) -> Result<(), StoreProblem> {
    match std::fs::remove_file(path) {
        Err(problem) if problem.kind() != ErrorKind::NotFound => Err(StoreProblem::Unavailable),
        _ => Ok(()),
    }
}

impl EncryptedStore {
    #[must_use]
    pub fn new(path: PathBuf, vault: Arc<Vault>, entropy: Arc<dyn Entropy>) -> Self {
        Self {
            path,
            vault,
            entropy,
        }
    }

    fn key(&self, generation: u64) -> Result<DatabaseKey, StoreProblem> {
        let entry = EntryName::new(KEY_ENTRY).map_err(unavailable)?;
        let lock = nessa_local_storage::open(
            &self.path.with_extension("key-lock"),
            nessa_local_storage::OpenMode::OpenOrCreate,
        )
        .map_err(unavailable)?;
        FileExt::lock_exclusive(&lock).map_err(unavailable)?;
        let mut key = Zeroizing::new([0u8; 32]);
        let saved = self.vault.read_in(generation, &entry);
        if let Some(saved) = saved.map_err(vault_problem)? {
            let saved = saved.into_zeroizing();
            if saved.len() != key.len() {
                return Err(StoreProblem::Unavailable);
            }
            key.copy_from_slice(&saved);
        } else {
            self.entropy.fill(key.as_mut()).map_err(unavailable)?;
            remove_if_there(&self.path)?;
            remove_if_there(&self.path.with_file_name(self.journal()?))?;
            self.vault
                .write_in(generation, &entry, key.as_ref())
                .map_err(vault_problem)?;
        }
        Ok(DatabaseKey::new(*key))
    }

    fn journal(&self) -> Result<String, StoreProblem> {
        let name = self.path.file_name().and_then(|name| name.to_str());
        name.map(|name| format!("{name}-journal"))
            .ok_or(StoreProblem::Unavailable)
    }

    fn open(&self, generation: u64) -> Result<Connection, StoreProblem> {
        let parent = self.path.parent().ok_or(StoreProblem::Unavailable)?;
        nessa_local_storage::create_directory(parent).map_err(unavailable)?;
        let schema = Schema::new(include_str!("schema.sql")).map_err(unavailable)?;
        open_encrypted(&self.path, &schema, &self.key(generation)?).map_err(unavailable)
    }

    async fn run<Value: Send + 'static>(
        &self,
        generation: u64,
        work: impl FnOnce(&Transaction<'_>) -> Result<Value, StoreProblem> + Send + 'static,
    ) -> Result<Value, StoreProblem> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut database = store.open(generation)?;
            let changes = database
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            let value = work(&changes)?;
            store
                .vault
                .within_generation(generation, || changes.commit())
                .map_err(vault_problem)?
                .map_err(unavailable)?;
            Ok(value)
        })
        .await
        .map_err(unavailable)?
    }
}

#[async_trait]
impl KeptStore for EncryptedStore {
    fn generation(&self) -> Option<u64> {
        self.vault.unlocked_generation()
    }

    async fn load(&self, generation: u64, account: &str) -> Result<Option<Kept>, StoreProblem> {
        let account = account.to_owned();
        self.run(generation, move |on| {
            let row = on
                .query_row(
                    "SELECT value FROM kept WHERE account = ?",
                    params![account],
                    |row| row.get::<_, Vec<u8>>(0).map(Zeroizing::new),
                )
                .optional()
                .map_err(unavailable)?;
            row.map(|row| from_row(&row).map_err(unavailable))
                .transpose()
        })
        .await
    }

    async fn save(&self, generation: u64, account: &str, kept: &Kept) -> Result<(), StoreProblem> {
        let account = account.to_owned();
        let row = to_row(kept).map_err(unavailable)?;
        self.run(generation, move |on| {
            on.execute(
                "INSERT INTO kept(account, value) VALUES(?, ?)
                 ON CONFLICT(account) DO UPDATE SET value = excluded.value",
                params![account, row.as_slice()],
            )
            .map(drop)
            .map_err(unavailable)
        })
        .await
    }
}

fn known_key(row: &Row<'_>, at: usize) -> nessa_local_database::rusqlite::Result<KnownKey> {
    Ok(KnownKey {
        version: row.get(at)?,
        halves: Halves {
            sealing: row.get(at + 1)?,
            signing: row.get(at + 2)?,
        },
        approver: row.get(at + 3)?,
    })
}

fn person_in(
    on: &Transaction<'_>,
    account: &str,
    person: &str,
) -> Result<Option<KnownPerson>, StoreProblem> {
    on.query_row(
        "SELECT version, sealing, signing, approver,
                approved_version, approved_sealing, approved_signing, approved_approver
         FROM people WHERE account = ? AND person = ?",
        params![account, person],
        |row| {
            let approved: Option<u32> = row.get(4)?;
            Ok(KnownPerson {
                newest: known_key(row, 0)?,
                approved: approved.map(|_| known_key(row, 4)).transpose()?,
            })
        },
    )
    .optional()
    .map_err(unavailable)
}

#[async_trait]
impl PeopleStore for EncryptedStore {
    async fn person(
        &self,
        generation: u64,
        account: &str,
        person: &str,
    ) -> Result<Option<KnownPerson>, StoreProblem> {
        let (account, person) = (account.to_owned(), person.to_owned());
        self.run(generation, move |on| person_in(on, &account, &person))
            .await
    }

    async fn trust(
        &self,
        generation: u64,
        account: &str,
        person: &str,
        had: Option<&KnownPerson>,
        now: &KnownPerson,
    ) -> Result<Trust, StoreProblem> {
        let (account, person) = (account.to_owned(), person.to_owned());
        let (had, now) = (had.cloned(), now.clone());
        self.run(generation, move |on| {
            if person_in(on, &account, &person)? != had {
                return Ok(Trust::Changed);
            }
            let known: i64 = on
                .query_row(
                    "SELECT COUNT(*) FROM people WHERE account = ?",
                    params![account],
                    |row| row.get(0),
                )
                .map_err(unavailable)?;
            if had.is_none() && known >= MOST_PEOPLE {
                return Ok(Trust::Full);
            }
            let approved = now.approved.as_ref();
            on.execute(
                "INSERT OR REPLACE INTO people(account, person, version, sealing, signing, approver,
                 approved_version, approved_sealing, approved_signing, approved_approver)
                 VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    account,
                    person,
                    now.newest.version,
                    now.newest.halves.sealing,
                    now.newest.halves.signing,
                    now.newest.approver,
                    approved.map(|one| one.version),
                    approved.map(|one| one.halves.sealing),
                    approved.map(|one| one.halves.signing),
                    approved.and_then(|one| one.approver),
                ],
            )
            .map_err(unavailable)?;
            Ok(Trust::Kept)
        })
        .await
    }
}

type ListName = [String; 3];

fn list_name(key: SeenKey<'_>) -> ListName {
    [key.account, key.owner, key.key].map(str::to_owned)
}

fn list_row(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<(i64, KeySeen)> {
    Ok((
        row.get(2)?,
        KeySeen {
            account_key_version: row.get(0)?,
            version: row.get(1)?,
            revision: 0,
            signature: row.get(3)?,
        },
    ))
}

fn list_in(on: &Transaction<'_>, name: &ListName) -> Result<Option<KeySeen>, StoreProblem> {
    let found = on.query_row(
        "SELECT account_key_version, version, revision, signature FROM lists
         WHERE account = ? AND owner = ? AND key = ?",
        params![name[0], name[1], name[2]],
        list_row,
    );
    let Some((revision, seen)) = found.optional().map_err(unavailable)? else {
        return Ok(None);
    };
    Ok(Some(KeySeen {
        revision: u64::try_from(revision).map_err(unavailable)?,
        ..seen
    }))
}

#[async_trait]
impl KeysSeen for EncryptedStore {
    async fn newest(
        &self,
        generation: u64,
        key: SeenKey<'_>,
    ) -> Result<Option<KeySeen>, StoreProblem> {
        let name = list_name(key);
        self.run(generation, move |on| list_in(on, &name)).await
    }

    async fn keep_the_newer(
        &self,
        generation: u64,
        key: SeenKey<'_>,
        seen: KeySeen,
    ) -> Result<KeySeen, StoreProblem> {
        let name = list_name(key);
        self.run(generation, move |on| {
            if let Some(kept) = list_in(on, &name)? {
                if kept == seen || !seen.may_be_after(&kept) {
                    return Ok(kept);
                }
            }
            let revision = i64::try_from(seen.revision).map_err(unavailable)?;
            on.execute(
                "INSERT INTO lists(account, owner, key, account_key_version, version, revision,
                 signature) VALUES(?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(account, owner, key) DO UPDATE SET
                 account_key_version = excluded.account_key_version, version = excluded.version,
                 revision = excluded.revision, signature = excluded.signature",
                params![
                    name[0],
                    name[1],
                    name[2],
                    seen.account_key_version,
                    seen.version,
                    revision,
                    seen.signature
                ],
            )
            .map_err(unavailable)?;
            Ok(seen)
        })
        .await
    }
}
