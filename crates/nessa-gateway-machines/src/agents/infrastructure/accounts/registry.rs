//! The registry's adapters: the SQLite rows, the folders under the gateway's
//! data directory, and random account ids.

use super::open;
use crate::agents::application::{
    purpose_name, AccountChange, AccountEvidence, AccountFolders, AccountIds,
    AccountProcessRecords, AccountStoreFailed, AccountView, AddedRequest, AgentAccountStore,
    ChangedBy, DefaultSet, FolderEntry, FolderFailed, GroupEnd, Inserted, KeyRequest, KeySet,
    LogoutOutcome, MarkedRemoving, NewProcessRecord, ProcessGroups, ProcessRecord, Renamed,
    MAX_OWN_ACCOUNTS,
};
use crate::agents::domain::accounts::{AccountLabel, AccountState, AgentAccount};
use nessa_auth::domain::PrincipalId;
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Row};
use nessa_types::agents::accounts::AccountPresence;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The rows and process records, in the agent accounts store. A clone
/// shares the one connection.
#[derive(Clone)]
pub struct SqliteAgentAccounts {
    connection: Arc<Mutex<Connection>>,
}

impl SqliteAgentAccounts {
    pub fn open(path: &Path) -> Result<Self, AccountStoreFailed> {
        if let Some(parent) = path.parent() {
            nessa_local_storage::create_directory(parent).map_err(|_| AccountStoreFailed)?;
        }
        let connection = open(path).map_err(|_| AccountStoreFailed)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

const COLUMNS: &str = "agent, id, owner, label, kind, state, revision, key_set";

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
    let key_set: bool = row.get(7)?;
    Ok(restore(
        &agent,
        &id,
        owner.as_deref(),
        &label,
        &kind,
        &state,
        revision,
    )
    .and_then(|account| account.with_key_set(key_set).ok()))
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
    let kind = kind_named(kind)?;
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

fn kind_named(kind: &str) -> Option<AccountKind> {
    match kind {
        "default" => Some(AccountKind::Default),
        "folder" => Some(AccountKind::Folder),
        "apiKey" => Some(AccountKind::ApiKey),
        _ => None,
    }
}

/// Write one change record in the caller's transaction.
fn record_change(
    connection: &Connection,
    evidence: &AccountEvidence,
) -> Result<(), AccountStoreFailed> {
    let mut fingerprint = None;
    let mut logout = None;
    let (change, request_id, kind, before, after, revision, default_before) = match &evidence.change
    {
        AccountChange::Added {
            label,
            kind,
            request_id,
        } => (
            "added",
            Some(request_id.as_str()),
            Some(kind_name(*kind)),
            None,
            Some(label.as_str()),
            None,
            None,
        ),
        AccountChange::Renamed {
            before,
            after,
            revision,
        } => (
            "renamed",
            None,
            None,
            Some(before.as_str()),
            Some(after.as_str()),
            Some(i64::try_from(*revision).map_err(failed)?),
            None,
        ),
        AccountChange::DefaultChosen { before } => (
            "defaultChosen",
            None,
            None,
            None,
            None,
            None,
            before.as_ref().map(AgentAccountId::as_str),
        ),
        AccountChange::KeySet {
            request_id,
            revision,
            fingerprint: asked,
        } => {
            fingerprint = Some(asked.as_str());
            (
                "keySet",
                Some(request_id.as_str()),
                None,
                None,
                None,
                Some(i64::try_from(*revision).map_err(failed)?),
                None,
            )
        }
        AccountChange::Removing { revision } => (
            "removing",
            None,
            None,
            None,
            None,
            Some(i64::try_from(*revision).map_err(failed)?),
            None,
        ),
        AccountChange::Removed { logout: ended } => {
            logout = Some(match ended {
                LogoutOutcome::Done => "done",
                LogoutOutcome::Failed => "failed",
                LogoutOutcome::Skipped => "skipped",
            });
            ("removed", None, None, None, None, None, None)
        }
    };
    connection
        .execute(
            "INSERT INTO agent_account_changes (change, agent, account, principal, role, \
             surface, committed_at_ms, request_id, kind, label_before, label_after, revision, \
             default_before, key_fingerprint, logout) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                change,
                evidence.agent.name(),
                evidence.account.as_str(),
                evidence.by.principal.as_str(),
                evidence.by.role,
                evidence.by.surface,
                evidence.by.at_ms,
                request_id,
                kind,
                before,
                after,
                revision,
                default_before,
                fingerprint,
                logout,
            ],
        )
        .map_err(failed)?;
    Ok(())
}

/// What `owner`'s add `request_id` asked for, from its change record.
fn added_request(
    connection: &Connection,
    owner: &PrincipalId,
    request_id: &str,
) -> Result<Option<AddedRequest>, AccountStoreFailed> {
    let asked: Option<(String, String, String, String)> = connection
        .query_row(
            "SELECT agent, account, label_after, kind FROM agent_account_changes \
             WHERE change = 'added' AND principal = ?1 AND request_id = ?2",
            params![owner.as_str(), request_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(failed)?;
    let Some((agent, account, label, kind)) = asked else {
        return Ok(None);
    };
    let agent = AgentId::parse(&agent).ok_or(AccountStoreFailed)?;
    let account = AgentAccountId::parse(&account).map_err(failed)?;
    let row = owned_row(connection, owner, agent, &account)?;
    Ok(Some(AddedRequest {
        agent,
        label: AccountLabel::parse(&label).map_err(failed)?,
        kind: kind_named(&kind).ok_or(AccountStoreFailed)?,
        account,
        row,
    }))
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
                    Ok((read_row(row)?, row.get::<_, bool>(8)?))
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

    fn found(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        self.connection()
            .query_row(
                &format!("SELECT {COLUMNS} FROM agent_accounts WHERE agent = ?1 AND id = ?2"),
                params![agent.name(), id.as_str()],
                read_row,
            )
            .optional()
            .map_err(failed)
            .map(Option::flatten)
    }

    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AddedRequest>, AccountStoreFailed> {
        added_request(&self.connection(), owner, request_id)
    }

    fn insert(
        &self,
        account: &AgentAccount,
        evidence: &AccountEvidence,
    ) -> Result<Inserted, AccountStoreFailed> {
        let AccountChange::Added { request_id, .. } = &evidence.change else {
            return Err(AccountStoreFailed);
        };
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let owner = account.owner().ok_or(AccountStoreFailed)?;
        if &evidence.by.principal != owner {
            return Err(AccountStoreFailed);
        }
        if let Some(made) = added_request(&transaction, owner, request_id)? {
            return Ok(Inserted::RequestUsed(made));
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
             (agent, id, owner, label, kind, state, revision) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                account.agent().name(),
                account.id().as_str(),
                owner.as_str(),
                account.label().as_str(),
                kind_name(account.kind()),
                state_name(account.state()),
                i64::try_from(account.revision()).map_err(failed)?,
            ],
        );
        inserted.map_err(failed)?;
        record_change(&transaction, evidence)?;
        transaction.commit().map_err(failed)?;
        Ok(Inserted::Committed)
    }

    fn rename(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, &by.principal, agent, id)? else {
            return Ok(Renamed::NotFound);
        };
        if account.revision() != expected_revision {
            return Ok(Renamed::RevisionMoved(account.revision()));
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
        record_change(
            &transaction,
            &AccountEvidence {
                by: by.clone(),
                agent,
                account: id.clone(),
                change: AccountChange::Renamed {
                    before: account.label().clone(),
                    after: label.clone(),
                    revision: renamed.revision(),
                },
            },
        )?;
        transaction.commit().map_err(failed)?;
        Ok(Renamed::Committed(renamed))
    }

    fn set_default(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed> {
        let owner = &by.principal;
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, owner, agent, id)? else {
            return Ok(DefaultSet::NotFound);
        };
        if account.state() != AccountState::Active {
            return Ok(DefaultSet::NotActive);
        }
        let before: Option<String> = transaction
            .query_row(
                "SELECT account FROM agent_account_defaults WHERE owner = ?1 AND agent = ?2",
                params![owner.as_str(), agent.name()],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        let before = before
            .map(|before| AgentAccountId::parse(&before).map_err(failed))
            .transpose()?;
        transaction
            .execute(
                "INSERT INTO agent_account_defaults (owner, agent, account) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (owner, agent) DO UPDATE SET account = excluded.account",
                params![owner.as_str(), agent.name(), id.as_str()],
            )
            .map_err(failed)?;
        record_change(
            &transaction,
            &AccountEvidence {
                by: by.clone(),
                agent,
                account: id.clone(),
                change: AccountChange::DefaultChosen { before },
            },
        )?;
        transaction.commit().map_err(failed)?;
        Ok(DefaultSet::Committed)
    }

    fn key_set_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<KeyRequest>, AccountStoreFailed> {
        let connection = self.connection();
        let asked: Option<(String, String, String)> = connection
            .query_row(
                "SELECT agent, account, key_fingerprint FROM agent_account_changes \
                 WHERE change = 'keySet' AND principal = ?1 AND request_id = ?2",
                params![owner.as_str(), request_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(failed)?;
        let Some((agent, account, fingerprint)) = asked else {
            return Ok(None);
        };
        let agent = AgentId::parse(&agent).ok_or(AccountStoreFailed)?;
        let account = AgentAccountId::parse(&account).map_err(failed)?;
        let row = owned_row(&connection, owner, agent, &account)?;
        Ok(Some(KeyRequest {
            agent,
            account,
            fingerprint,
            row,
        }))
    }

    fn set_key(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
        request_id: &str,
        fingerprint: &str,
    ) -> Result<KeySet, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, &by.principal, agent, id)? else {
            return Ok(KeySet::NotFound);
        };
        if account.state() != AccountState::Active {
            return Ok(KeySet::NotActive);
        }
        if account.revision() != expected_revision {
            return Ok(KeySet::RevisionMoved(account.revision()));
        }
        if account.kind() != AccountKind::ApiKey {
            return Ok(KeySet::NotApiKey);
        }
        let keyed = account.keyed();
        transaction
            .execute(
                "UPDATE agent_accounts SET key_set = 1, revision = ?3 WHERE agent = ?1 AND id = ?2",
                params![
                    agent.name(),
                    id.as_str(),
                    i64::try_from(keyed.revision()).map_err(failed)?
                ],
            )
            .map_err(failed)?;
        record_change(
            &transaction,
            &AccountEvidence {
                by: by.clone(),
                agent,
                account: id.clone(),
                change: AccountChange::KeySet {
                    request_id: request_id.to_owned(),
                    revision: keyed.revision(),
                    fingerprint: fingerprint.to_owned(),
                },
            },
        )?;
        transaction.commit().map_err(failed)?;
        Ok(KeySet::Committed(keyed))
    }

    fn mark_removing(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
    ) -> Result<MarkedRemoving, AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let Some(account) = owned_row(&transaction, &by.principal, agent, id)? else {
            return Ok(MarkedRemoving::NotFound);
        };
        if account.state() == AccountState::Removing {
            return Ok(MarkedRemoving::AlreadyRemoving(account));
        }
        if account.revision() != expected_revision {
            return Ok(MarkedRemoving::RevisionMoved(account.revision()));
        }
        let Ok(marked) = account.marked_removing() else {
            return Ok(MarkedRemoving::NotFound);
        };
        transaction
            .execute(
                "UPDATE agent_accounts SET state = 'removing', revision = ?3 \
                 WHERE agent = ?1 AND id = ?2",
                params![
                    agent.name(),
                    id.as_str(),
                    i64::try_from(marked.revision()).map_err(failed)?
                ],
            )
            .map_err(failed)?;
        record_change(
            &transaction,
            &AccountEvidence {
                by: by.clone(),
                agent,
                account: id.clone(),
                change: AccountChange::Removing {
                    revision: marked.revision(),
                },
            },
        )?;
        transaction.commit().map_err(failed)?;
        Ok(MarkedRemoving::Committed(marked))
    }

    fn removing(&self) -> Result<Vec<AgentAccount>, AccountStoreFailed> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM agent_accounts WHERE state = 'removing' ORDER BY rowid"
            ))
            .map_err(failed)?;
        let rows = statement.query_map([], read_row).map_err(failed)?;
        let mut removing = Vec::new();
        for row in rows {
            removing.push(row.map_err(failed)?.ok_or(AccountStoreFailed)?);
        }
        Ok(removing)
    }

    fn delete_removed(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        logout: LogoutOutcome,
    ) -> Result<(), AccountStoreFailed> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(failed)?;
        let deleted = transaction
            .execute(
                "DELETE FROM agent_accounts WHERE agent = ?1 AND id = ?2 AND state = 'removing'",
                params![agent.name(), id.as_str()],
            )
            .map_err(failed)?;
        if deleted == 0 {
            return Ok(());
        }
        record_change(
            &transaction,
            &AccountEvidence {
                by: by.clone(),
                agent,
                account: id.clone(),
                change: AccountChange::Removed { logout },
            },
        )?;
        transaction.commit().map_err(failed)?;
        Ok(())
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
            let (Some(agent), Ok(id)) = (AgentId::parse(&agent), AgentAccountId::parse(&id)) else {
                tracing::warn!("an account row names no agent or account; it is kept, unused");
                continue;
            };
            added.push((agent, id));
        }
        Ok(added)
    }
}

impl AccountProcessRecords for SqliteAgentAccounts {
    fn presence(
        &self,
        agent: AgentId,
        account: &AgentAccountId,
    ) -> Result<AccountPresence, AccountStoreFailed> {
        let state: Option<String> = self
            .connection()
            .query_row(
                "SELECT state FROM agent_accounts WHERE agent = ?1 AND id = ?2",
                params![agent.name(), account.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        Ok(match state.as_deref() {
            None => AccountPresence::Gone,
            Some("active") => AccountPresence::Active,
            Some("removing") => AccountPresence::Removing,
            Some(_) => return Err(AccountStoreFailed),
        })
    }

    fn record(&self, record: &NewProcessRecord<'_>) -> Result<i64, AccountStoreFailed> {
        let connection = self.connection();
        connection
            .execute(
                "INSERT INTO agent_account_processes \
                 (agent, account, purpose, gateway_run, admitted_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    record.agent.name(),
                    record.account.as_str(),
                    purpose_name(record.purpose),
                    record.gateway_run,
                    record.admitted_at_ms,
                ],
            )
            .map_err(failed)?;
        Ok(connection.last_insert_rowid())
    }

    fn spawned(&self, sequence: i64, group: u32, started: u64) -> Result<(), AccountStoreFailed> {
        let started = i64::try_from(started).map_err(failed)?;
        let changed = self
            .connection()
            .execute(
                "UPDATE agent_account_processes SET process_group = ?2, process_start = ?3 \
                 WHERE sequence = ?1",
                params![sequence, i64::from(group), started],
            )
            .map_err(failed)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(AccountStoreFailed)
        }
    }

    fn forget(&self, sequence: i64) -> Result<(), AccountStoreFailed> {
        self.connection()
            .execute(
                "DELETE FROM agent_account_processes WHERE sequence = ?1",
                params![sequence],
            )
            .map_err(failed)?;
        Ok(())
    }

    fn left_by_other_runs(&self, run: &str) -> Result<Vec<ProcessRecord>, AccountStoreFailed> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT sequence, process_group, process_start, gateway_run, agent, account \
                 FROM agent_account_processes WHERE gateway_run <> ?1 ORDER BY sequence",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(params![run], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })
            .map_err(failed)?;
        let mut records = Vec::new();
        for row in rows {
            let (sequence, group, started, run, agent, account) = row.map_err(failed)?;
            let spawned = match (group, started) {
                (Some(group), Some(started)) => Some((
                    u32::try_from(group).map_err(failed)?,
                    u64::try_from(started).map_err(failed)?,
                )),
                _ => None,
            };
            records.push(ProcessRecord {
                sequence,
                agent: AgentId::parse(&agent).ok_or(AccountStoreFailed)?,
                account: AgentAccountId::parse(&account).map_err(failed)?,
                run,
                spawned,
            });
        }
        Ok(records)
    }
}

/// The machine's process groups, read and ended through the system.
pub struct SystemProcessGroups;

impl ProcessGroups for SystemProcessGroups {
    fn started(&self, group: u32) -> Option<u64> {
        use nessa_processes::{Processes, SystemProcesses};
        SystemProcesses.facts(group).map(|facts| facts.started)
    }

    fn boot(&self) -> Option<u64> {
        boot_time()
    }

    fn still_runs(&self, group: u32, started: u64) -> bool {
        use nessa_processes::{Processes, SystemProcesses};
        if started == 0 {
            return false;
        }
        match SystemProcesses.facts(group) {
            Some(facts) => facts.started == started,
            None => group_members(group).into_iter().any(|member| {
                SystemProcesses
                    .facts(member)
                    .is_some_and(|facts| facts.started >= started)
            }),
        }
    }

    #[cfg(unix)]
    fn end(&self, group: u32, started: u64) -> GroupEnd {
        let Some(target) = libc::pid_t::try_from(group).ok().filter(|group| *group > 1) else {
            return GroupEnd::Unconfirmed;
        };
        // SAFETY: killpg only sends a signal to the named group.
        let sent = unsafe { libc::killpg(target, libc::SIGKILL) } == 0;
        if !sent && std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH) {
            return GroupEnd::Unconfirmed;
        }
        for _ in 0..END_CHECKS {
            if !self.still_runs(group, started) {
                return GroupEnd::Gone;
            }
            nessa_timer::clock::os::sleep(END_CHECK_EVERY);
        }
        if self.still_runs(group, started) {
            GroupEnd::Unconfirmed
        } else {
            GroupEnd::Gone
        }
    }

    #[cfg(not(unix))]
    fn end(&self, _group: u32, _started: u64) -> GroupEnd {
        GroupEnd::Unconfirmed
    }
}

/// How often, and how many times, ending a group looks whether it is gone:
/// two seconds in all, once per group an older run left, before serving.
#[cfg(unix)]
const END_CHECK_EVERY: std::time::Duration = std::time::Duration::from_millis(20);
#[cfg(unix)]
const END_CHECKS: u32 = 100;

/// The processes whose process group is `group`.
#[cfg(target_os = "linux")]
fn group_members(group: u32) -> Vec<u32> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|stat| {
                    let rest = &stat[stat.rfind(')')? + 1..];
                    rest.split_whitespace().nth(2)?.parse::<u32>().ok()
                })
                == Some(group)
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn group_members(group: u32) -> Vec<u32> {
    const PROC_PGRP_ONLY: u32 = 2;
    let mut pids = vec![0 as libc::pid_t; 4096];
    let bytes = libc::c_int::try_from(pids.len() * std::mem::size_of::<libc::pid_t>())
        .unwrap_or(libc::c_int::MAX);
    // SAFETY: proc_listpids writes at most `bytes` into the buffer it is given.
    let wrote =
        unsafe { libc::proc_listpids(PROC_PGRP_ONLY, group, pids.as_mut_ptr().cast(), bytes) };
    let count = usize::try_from(wrote).unwrap_or(0) / std::mem::size_of::<libc::pid_t>();
    pids.into_iter()
        .take(count)
        .filter_map(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid > 0)
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn group_members(_: u32) -> Vec<u32> {
    Vec::new()
}

/// When the machine booted, in seconds since the epoch.
#[cfg(target_os = "linux")]
fn boot_time() -> Option<u64> {
    std::fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("btime ")?.trim().parse().ok())
}

#[cfg(target_os = "macos")]
fn boot_time() -> Option<u64> {
    let mut booted: libc::timeval = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut size = std::mem::size_of::<libc::timeval>();
    // SAFETY: sysctlbyname writes at most `size` bytes into the timeval it is given.
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.boottime".as_ptr(),
            (&mut booted as *mut libc::timeval).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (read == 0)
        .then(|| u64::try_from(booted.tv_sec).ok())
        .flatten()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn boot_time() -> Option<u64> {
    None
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
}

impl AccountFolders for DiskAccountFolders {
    fn path(&self, agent: AgentId, id: &AgentAccountId) -> PathBuf {
        self.root.join(agent.name()).join(id.as_str())
    }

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
