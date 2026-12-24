//! An `apiKey` account's key (docs/design/agent-accounts.md, state page
//! docs/state/services/gateway/agent-account-keys.md).
//!
//! ```text
//! agentAccounts.setKey ──▶ AgentAccounts::set_key ──▶ change lock
//!   ──▶ retry? answer its first result
//!   ──▶ active, at the revision read? ──▶ key written ──▶ change recorded
//!                                       (not recorded: the key found is put back)
//! each start on the account ──▶ AccountKey::read ─[change lock]─▶ the key now in its keychain item
//! ```
//!
//! The registry is the only writer of an account's key. The key is written
//! before the change is recorded (`SecretFirst`), under the same lock a
//! removal takes for its steps (`Locking`), and only while the account is
//! active (`ActiveOnly`), so an answered change is the key in use and no key
//! outlives its account.

use std::sync::{Arc, Mutex, PoisonError};

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{AccountCommandError, AgentAccounts, KeyRequest, KeySet};
use crate::agents::application::account_policy::{AccountCaller, AccountManagement};
use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
};
use crate::agents::domain::accounts::{AccountState, AgentAccount};
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AccountKind, AgentId};

/// The longest key, in bytes, as the wire bounds it.
pub const MAX_KEY_BYTES: usize = 4096;

/// The key store could not answer or could not write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFailed;

/// Where `apiKey` accounts' keys are kept: one entry per account, named by
/// the account. Only the registry writes or deletes one.
pub trait AccountKeys: Send + Sync {
    fn read(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed>;
    fn write(&self, agent: AgentId, id: &AgentAccountId, key: &[u8]) -> Result<(), KeyFailed>;
    /// Delete the entry; one already gone is done.
    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed>;
}

/// No key store: no key can be set, and none is read.
pub struct NoAccountKeys;

impl AccountKeys for NoAccountKeys {
    fn read(
        &self,
        _: AgentId,
        _: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed> {
        Ok(None)
    }
    fn write(&self, _: AgentId, _: &AgentAccountId, _: &[u8]) -> Result<(), KeyFailed> {
        Err(KeyFailed)
    }
    fn delete(&self, _: AgentId, _: &AgentAccountId) -> Result<(), KeyFailed> {
        Ok(())
    }
}

/// One `apiKey` account's key as a launch reads it: from the key store, at
/// each start, so a key set later is the next start's key.
#[derive(Clone)]
pub struct AccountKey {
    keys: Arc<dyn AccountKeys>,
    /// The registry's change lock: a read waits for a key change in flight
    /// to commit or put the key back (`ReadLocked`).
    changing: Arc<Mutex<()>>,
    agent: AgentId,
    id: AgentAccountId,
}

impl AccountKey {
    /// `agent`'s account `id`'s key, read from `keys`.
    pub fn new(keys: Arc<dyn AccountKeys>, agent: AgentId, id: AgentAccountId) -> Self {
        Self::under(keys, Arc::default(), agent, id)
    }

    /// As [`Self::new`], each read taken under `changing`.
    fn under(
        keys: Arc<dyn AccountKeys>,
        changing: Arc<Mutex<()>>,
        agent: AgentId,
        id: AgentAccountId,
    ) -> Self {
        Self {
            keys,
            changing,
            agent,
            id,
        }
    }
}

impl PartialEq for AccountKey {
    fn eq(&self, other: &Self) -> bool {
        self.agent == other.agent && self.id == other.id
    }
}

impl Eq for AccountKey {}

impl std::fmt::Debug for AccountKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountKey")
            .field("agent", &self.agent)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl AgentCredentialSource for AccountKey {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        if agent != self.agent {
            return Ok(None);
        }
        let read = {
            let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
            self.keys.read(agent, &self.id)
        };
        match read {
            Ok(Some(key)) => AgentCredential::new(AgentCredentialKind::ApiKey, key.to_vec())
                .map(Some)
                .map_err(|_| AgentCredentialFailure::Invalid),
            Ok(None) => Ok(None),
            Err(KeyFailed) => Err(AgentCredentialFailure::Unavailable),
        }
    }
}

fn fits(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_BYTES && key.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Names a key in a change record without holding it.
fn fingerprint(agent: AgentId, id: &AgentAccountId, key: &str) -> String {
    let digest = Sha256::new()
        .chain_update(b"nessa-agent-account-key\0")
        .chain_update(agent.name().as_bytes())
        .chain_update([0])
        .chain_update(id.as_str().as_bytes())
        .chain_update([0])
        .chain_update(key.as_bytes())
        .finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// One key change as the person asked it.
pub struct SetKey<'a> {
    pub caller: &'a AccountCaller,
    pub agent: AgentId,
    pub id: &'a AgentAccountId,
    pub key: &'a str,
    pub expected_revision: u64,
    pub request_id: &'a str,
}

impl AgentAccounts {
    /// The key a launch on `agent`'s account `id` reads at each start.
    pub(super) fn key_of(&self, agent: AgentId, id: &AgentAccountId) -> AccountKey {
        AccountKey::under(self.keys.clone(), self.changing.clone(), agent, id.clone())
    }

    /// Set an `apiKey` account's key at the revision the person saw. A retry
    /// with the same request id answers the account the first attempt
    /// changed, checked against the key it asked for.
    ///
    /// # Errors
    /// `InvalidKey` for a key that is empty, too long or not printable ASCII;
    /// `NotFound` and `Forbidden` as the policy and the rows answer;
    /// `KindNotOffered` for an account that keeps no key; `NotActive` once it
    /// is being removed; `RevisionMoved`; `RequestReused` for a retry with
    /// another account or key; `Unavailable` when the key or the record
    /// could not be written.
    pub fn set_key(&self, asked: SetKey<'_>) -> Result<AgentAccount, AccountCommandError> {
        let SetKey {
            caller,
            agent,
            id,
            key,
            expected_revision,
            request_id,
        } = asked;
        if !fits(key) {
            return Err(AccountCommandError::InvalidKey);
        }
        let asked_key = fingerprint(agent, id, key);
        let row = self.admitted(caller, AccountManagement::SignIn, agent, id)?;
        if row.kind() != AccountKind::ApiKey {
            return Err(AccountCommandError::KindNotOffered);
        }
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = self.store.key_set_by(&caller.principal, request_id)? {
            return answer_retry(made, agent, id, &asked_key);
        }
        let row = self
            .store
            .found(agent, id)?
            .ok_or(AccountCommandError::NotFound)?;
        if row.state() != AccountState::Active {
            return Err(AccountCommandError::NotActive);
        }
        if row.revision() != expected_revision {
            return Err(AccountCommandError::RevisionMoved(row.revision()));
        }
        let found = self
            .keys
            .read(agent, id)
            .map_err(|KeyFailed| AccountCommandError::Unavailable)?;
        self.keys
            .write(agent, id, key.as_bytes())
            .map_err(|KeyFailed| AccountCommandError::Unavailable)?;
        let recorded = self.store.set_key(
            &self.changed_by(caller),
            agent,
            id,
            expected_revision,
            request_id,
            &asked_key,
        );
        let stands = match &recorded {
            Ok(KeySet::Committed(_)) => true,
            Ok(_) => false,
            Err(_) => !matches!(
                self.store.key_set_by(&caller.principal, request_id),
                Ok(None)
            ),
        };
        if !stands {
            let put_back = match &found {
                Some(found) => self.keys.write(agent, id, found),
                None => self.keys.delete(agent, id),
            };
            if put_back.is_err() {
                tracing::error!(
                    agent = agent.name(),
                    account = id.as_str(),
                    "an account key change was not recorded and the key it replaced could not be put back"
                );
                return Err(AccountCommandError::Unavailable);
            }
        }
        match recorded? {
            KeySet::Committed(account) => Ok(account),
            KeySet::NotFound => Err(AccountCommandError::NotFound),
            KeySet::NotActive => Err(AccountCommandError::NotActive),
            KeySet::RevisionMoved(now) => Err(AccountCommandError::RevisionMoved(now)),
            KeySet::NotApiKey => Err(AccountCommandError::KindNotOffered),
        }
    }
}

fn answer_retry(
    made: KeyRequest,
    agent: AgentId,
    id: &AgentAccountId,
    asked_key: &str,
) -> Result<AgentAccount, AccountCommandError> {
    if made.agent != agent || made.account != *id || made.fingerprint != asked_key {
        return Err(AccountCommandError::RequestReused);
    }
    made.row.ok_or(AccountCommandError::NotFound)
}
