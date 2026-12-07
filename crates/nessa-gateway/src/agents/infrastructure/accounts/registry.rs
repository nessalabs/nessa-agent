//! The registry's adapters: the SQLite rows, the folders under the gateway's
//! data directory, and random account ids.

use super::open;
use crate::agents::application::{
    AccountFolders, AccountIds, AccountStoreFailed, AccountView, AgentAccountStore, DefaultSet,
    FolderEntry, FolderFailed, Inserted, Renamed, MAX_OWN_ACCOUNTS,
};
use crate::agents::domain::accounts::{AccountLabel, AccountState, AgentAccount};
use nessa_auth::domain::PrincipalId;
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Row};
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The rows, in the agent accounts store.
pub struct SqliteAgentAccounts {
    connection: Mutex<Connection>,
}

impl SqliteAgentAccounts {
    pub fn open(path: &Path) -> Result<Self, AccountStoreFailed> {
        if let Some(parent) = path.parent() {
            nessa_local_storage::create_directory(parent).map_err(|_| AccountStoreFailed)?;
        }
        let connection = open(path).map_err(|_| AccountStoreFailed)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

const COLUMNS: &str = "agent, id, owner, label, kind, state, revision";

fn kind_name(kind: AccountKind) -> &'static str {
    match kind {
        AccountKind::Default => "default",
        AccountKind::Folder => "folder",
        AccountKind::ApiKey => "apiKey",
    }
}

fn state_name(state: AccountState) -> &'static str {
    match state {
        AccountState::Active => "active",
        AccountState::Removing => "removing",
    }
}

fn read_row(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<Option<AgentAccount>> {
    let agent: String = row.get(0)?;
    let id: String = row.get(1)?;
    let owner: Option<String> = row.get(2)?;
    let label: String = row.get(3)?;
    let kind: String = row.get(4)?;
    let state: String = row.get(5)?;
    let revision: i64 = row.get(6)?;
    Ok(restore(
        &agent,
        &id,
        owner.as_deref(),
        &label,
        &kind,
        &state,
        revision,
    ))
}

fn restore(
    agent: &str,
    id: &str,
    owner: Option<&str>,
    label: &str,
    kind: &str,
    state: &str,
    revision: i64,
) -> Option<AgentAccount> {
    let kind = match kind {
        "default" => AccountKind::Default,
        "folder" => AccountKind::Folder,
        "apiKey" => AccountKind::ApiKey,
        _ => return None,
    };
    let state = match state {
        "active" => AccountState::Active,
        "removing" => AccountState::Removing,
        _ => return None,
    };
    let owner = match owner {
        Some(owner) => Some(PrincipalId::new(owner).ok()?),
        None => None,
    };
    AgentAccount::restored(
        AgentAccountId::parse(id).ok()?,
        AgentId::parse(agent)?,
        owner,
        AccountLabel::parse(label).ok()?,
        kind,
        state,
        u64::try_from(revision).ok()?,
    )
    .ok()
}

fn failed<T>(_: T) -> AccountStoreFailed {
    AccountStoreFailed
}

fn owned_row(
    connection: &Connection,
    owner: &PrincipalId,
    agent: AgentId,
    id: &AgentAccountId,
) -> Result<Option<AgentAccount>, AccountStoreFailed> {
    connection
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM agent_accounts WHERE agent = ?1 AND id = ?2 \
                 AND (owner IS NULL OR owner = ?3)"
            ),
            params![agent.name(), id.as_str(), owner.as_str()],
            read_row,
        )
        .optional()
        .map_err(failed)
        .map(Option::flatten)
}

impl AgentAccountStore for SqliteAgentAccounts {
    fn seed_defaults(
        &self,
        agents: &[AgentId],
        label: &AccountLabel,
    ) -> Result<(), AccountStoreFailed> {
        let connection = self.connection();
        for agent in agents {
            connection
                .execute(
                    "INSERT OR IGNORE INTO agent_accounts \
                     (agent, id, owner, label, kind, state, revision) \
                     VALUES (?1, 'default', NULL, ?2, 'default', 'active', 0)",
                    params![agent.name(), label.as_str()],
                )
                .map_err(failed)?;
        }
        Ok(())
    }

    fn visible(
        &self,
        owner: &PrincipalId,
        agents: &[AgentId],
    ) -> Result<Vec<AccountView>, AccountStoreFailed> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(&format!(
                "SELECT {COLUMNS}, EXISTS (SELECT 1 FROM agent_account_defaults d \
                 WHERE d.owner = ?2 AND d.agent = a.agent AND d.account = a.id) \
                 FROM agent_accounts a WHERE a.agent = ?1 AND (a.owner IS NULL OR a.owner = ?2) \
                 ORDER BY a.id <> 'default', a.rowid"
            ))
            .map_err(failed)?;
        let mut views = Vec::new();
        for agent in agents {
            let rows = statement
                .query_map(params![agent.name(), owner.as_str()], |row| {
                    Ok((read_row(row)?, row.get::<_, bool>(7)?))
                })
                .map_err(failed)?;
            for row in rows {
                let (account, is_default) = row.map_err(failed)?;
                let account = account.ok_or(AccountStoreFailed)?;
                views.push(AccountView {
                    account,
                    is_default,
                });
            }
        }
        Ok(views)
    }

    fn row(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        owned_row(&self.connection(), owner, agent, id)
    }

    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        self.connection()
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM agent_accounts WHERE owner = ?1 AND request_id = ?2"
                ),
                params![owner.as_str(), request_id],
                read_row,
            )
            .optional()
            .map_err(failed)?
            .map(|row| row.ok_or(AccountStoreFailed))
            .transpose()
    }

    fn insert(
        &self,
        account: &AgentAccount,
        request_id: &str,
    ) -> Result<Inserted, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let owner = account.owner().ok_or(AccountStoreFailed)?;
        let made: Option<Option<AgentAccount>> = transaction
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM agent_accounts WHERE owner = ?1 AND request_id = ?2"
                ),
                params![owner.as_str(), request_id],
                read_row,
            )
            .optional()
            .map_err(failed)?;
        if let Some(made) = made {
            return Ok(Inserted::RequestUsed(made.ok_or(AccountStoreFailed)?));
        }
        let label_taken: bool = transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM agent_accounts \
                 WHERE agent = ?1 AND (owner = ?2 OR owner IS NULL) AND label = ?3)",
                params![
                    account.agent().name(),
                    owner.as_str(),
                    account.label().as_str()
                ],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if label_taken {
            return Ok(Inserted::LabelTaken);
        }
        let own: i64 = transaction
            .query_row(
                "SELECT count(*) FROM agent_accounts WHERE owner = ?1",
                params![owner.as_str()],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if usize::try_from(own).map_err(failed)? >= MAX_OWN_ACCOUNTS {
            return Ok(Inserted::Full);
        }
        let inserted = transaction.execute(
            "INSERT INTO agent_accounts \
             (agent, id, owner, label, kind, state, revision, request_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                account.agent().name(),
                account.id().as_str(),
                owner.as_str(),
                account.label().as_str(),
                kind_name(account.kind()),
                state_name(account.state()),
                i64::try_from(account.revision()).map_err(failed)?,
                request_id,
            ],
        );
        inserted.map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(Inserted::Committed)
    }

    fn rename(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, owner, agent, id)? else {
            return Ok(Renamed::NotFound);
        };
        if account.revision() != expected_revision {
            return Ok(Renamed::RevisionMoved);
        }
        let taken: bool = match account.owner() {
            Some(made_by) => transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM agent_accounts \
                 WHERE agent = ?1 AND (owner = ?2 OR owner IS NULL) AND label = ?3 AND id <> ?4)",
                params![agent.name(), made_by.as_str(), label.as_str(), id.as_str()],
                |row| row.get(0),
            ),
            None => transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM agent_accounts \
                 WHERE agent = ?1 AND label = ?2 AND id <> ?3)",
                params![agent.name(), label.as_str(), id.as_str()],
                |row| row.get(0),
            ),
        }
        .map_err(failed)?;
        if taken {
            return Ok(Renamed::LabelTaken);
        }
        let renamed = account.renamed(label.clone());
        transaction
            .execute(
                "UPDATE agent_accounts SET label = ?3, revision = ?4 WHERE agent = ?1 AND id = ?2",
                params![
                    agent.name(),
                    id.as_str(),
                    label.as_str(),
                    i64::try_from(renamed.revision()).map_err(failed)?
                ],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(Renamed::Committed(renamed))
    }

    fn set_default(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, owner, agent, id)? else {
            return Ok(DefaultSet::NotFound);
        };
        if account.state() != AccountState::Active {
            return Ok(DefaultSet::NotActive);
        }
        transaction
            .execute(
                "INSERT INTO agent_account_defaults (owner, agent, account) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (owner, agent) DO UPDATE SET account = excluded.account",
                params![owner.as_str(), agent.name(), id.as_str()],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(DefaultSet::Committed)
    }

    fn added(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountStoreFailed> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT agent, id FROM agent_accounts WHERE id <> 'default'")
            .map_err(failed)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(failed)?;
        let mut added = Vec::new();
        for row in rows {
            let (agent, id) = row.map_err(failed)?;
            let agent = AgentId::parse(&agent).ok_or(AccountStoreFailed)?;
            let id = AgentAccountId::parse(&id).map_err(failed)?;
            added.push((agent, id));
        }
        Ok(added)
    }
}

/// `accounts/<agent>/<id>/` under the gateway's data directory, each made
/// private to this user.
pub struct DiskAccountFolders {
    root: PathBuf,
}

impl DiskAccountFolders {
    /// Folders beneath `data`, in `accounts/`.
    pub fn new(data: &Path) -> Self {
        Self {
            root: data.join("accounts"),
        }
    }

    /// Where an account's folder is.
    pub fn path(&self, agent: AgentId, id: &AgentAccountId) -> PathBuf {
        self.root.join(agent.name()).join(id.as_str())
    }
}

impl AccountFolders for DiskAccountFolders {
    fn make(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed> {
        nessa_local_storage::create_directory(&self.root).map_err(|_| FolderFailed)?;
        if std::fs::symlink_metadata(self.path(agent, id)).is_ok() {
            return Err(FolderFailed);
        }
        let relative = Path::new(agent.name()).join(id.as_str());
        nessa_local_storage::create_private_directory_tree_beneath(&self.root, &relative)
            .map_err(|_| FolderFailed)
    }

    fn listed(&self) -> Result<Vec<FolderEntry>, FolderFailed> {
        let agents = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(FolderFailed),
        };
        let mut listed = Vec::new();
        for agent_entry in agents {
            let agent_entry = agent_entry.map_err(|_| FolderFailed)?;
            let Some(agent) = agent_entry.file_name().to_str().and_then(AgentId::parse) else {
                continue;
            };
            if !agent_entry.file_type().map_err(|_| FolderFailed)?.is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(agent_entry.path()).map_err(|_| FolderFailed)? {
                let entry = entry.map_err(|_| FolderFailed)?;
                let Some(id) = entry
                    .file_name()
                    .to_str()
                    .and_then(|name| AgentAccountId::parse(name).ok())
                else {
                    continue;
                };
                if !id.is_default() {
                    listed.push(FolderEntry { agent, id });
                }
            }
        }
        Ok(listed)
    }

    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed> {
        if id.is_default() {
            return Err(FolderFailed);
        }
        let real_directory = |path: &Path| {
            std::fs::symlink_metadata(path).map(|metadata| metadata.file_type().is_dir())
        };
        for path in [self.root.clone(), self.root.join(agent.name())] {
            match real_directory(&path) {
                Ok(true) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                _ => return Err(FolderFailed),
            }
        }
        match std::fs::remove_dir_all(self.path(agent, id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(FolderFailed),
        }
    }
}

/// Ids from the operating system's random source.
pub struct RandomAccountIds;

impl AccountIds for RandomAccountIds {
    fn next(&self) -> AgentAccountId {
        const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        let mut bytes = [0_u8; 10];
        getrandom::fill(&mut bytes).expect("the operating system's random source failed");
        let suffix: String = bytes
            .iter()
            .map(|byte| ALPHABET[usize::from(byte & 31)] as char)
            .collect();
        AgentAccountId::parse(&format!("acct_{suffix}")).expect("ten base32 characters")
    }
}
