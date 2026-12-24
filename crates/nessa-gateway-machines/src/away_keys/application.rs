use std::{fmt, sync::Arc};

use async_trait::async_trait;
use nessa_types::agents::{vendors::compiled, AgentCredentialKind, AgentId};
use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use zeroize::{Zeroize, Zeroizing};

const SHORTEST_KEY: usize = 20;
const LONGEST_KEY: usize = 512;

#[derive(Clone, PartialEq, Eq)]
pub struct KeyText(Zeroizing<String>);

impl KeyText {
    pub fn new(key: Zeroizing<String>) -> Option<Self> {
        let printed = key.bytes().all(|byte| byte.is_ascii_graphic());
        (printed && (SHORTEST_KEY..=LONGEST_KEY).contains(&key.len())).then_some(Self(key))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn into_text(self) -> Zeroizing<String> {
        self.0
    }
}

impl fmt::Debug for KeyText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyText(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyError {
    NotTaken,
    NotSaved,
    NotAllowed,
    Unreadable,
    VaultLocked,
    StorageUnavailable,
    Unrecorded { done: bool },
}

impl KeyError {
    const fn word(self) -> &'static str {
        match self {
            Self::NotTaken => "not_taken",
            Self::NotSaved => "not_saved",
            Self::NotAllowed => "not_allowed",
            Self::Unreadable => "unreadable",
            Self::VaultLocked => "vault_locked",
            Self::StorageUnavailable => "storage_unavailable",
            Self::Unrecorded { .. } => "unrecorded",
        }
    }
}

impl From<SecretUnavailable> for KeyError {
    fn from(problem: SecretUnavailable) -> Self {
        match problem {
            SecretUnavailable::Locked => Self::VaultLocked,
            SecretUnavailable::Unavailable => Self::StorageUnavailable,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    SaveAsked,
    Saved,
    SaveFailed(&'static str),
    ForgetAsked,
    Forgotten,
    ForgetFailed(&'static str),
    Lent,
    NotLent(&'static str),
    Borrowed,
    NotBorrowed(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub request: &'a str,
    pub by: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub request: Option<String>,
    pub agent: String,
    pub action: KeyAction,
    pub had_one: Option<bool>,
    pub thread: Option<String>,
    pub machine: Option<String>,
    pub by: String,
}

#[async_trait]
pub trait KeyAudit: Send + Sync {
    async fn record(&self, event: KeyEvent) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyUse {
    pub thread: String,
    pub machine: String,
    pub made_for_it: bool,
    pub agent: String,
    pub who: String,
}

pub trait KeyPolicy: Send + Sync {
    fn may_use(&self, owner: &str, wanted: &KeyUse) -> bool;
}

pub struct KeyEntry {
    pub agent: AgentId,
    pub entry: Arc<dyn SecretStore>,
}

#[derive(Serialize, Deserialize)]
struct SavedKey {
    owner: String,
    key: String,
}

impl Drop for SavedKey {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

pub fn takes_a_key(agent: AgentId) -> bool {
    compiled(agent).is_some_and(|facts| {
        let kinds = facts.kept_environment();
        facts.needs_sign_in
            && kinds
                .iter()
                .any(|(_, kind)| *kind == AgentCredentialKind::ApiKey)
    })
}

pub struct AwayKeys {
    entries: Vec<KeyEntry>,
    policy: Arc<dyn KeyPolicy>,
    audit: Arc<dyn KeyAudit>,
    changing: Mutex<()>,
}

async fn on_entry<T: Send + 'static>(
    entry: &Arc<dyn SecretStore>,
    act: impl FnOnce(&dyn SecretStore) -> Result<T, SecretUnavailable> + Send + 'static,
) -> Result<T, KeyError> {
    let entry = entry.clone();
    let done = nessa_telemetry::blocking(move || act(entry.as_ref())).await;
    Ok(done.unwrap_or(Err(SecretUnavailable::Unavailable))?)
}

impl AwayKeys {
    pub fn new(
        entries: Vec<KeyEntry>,
        policy: Arc<dyn KeyPolicy>,
        audit: Arc<dyn KeyAudit>,
    ) -> Self {
        let entries = entries.into_iter();
        Self {
            entries: entries.filter(|one| takes_a_key(one.agent)).collect(),
            policy,
            audit,
            changing: Mutex::new(()),
        }
    }

    pub async fn list(&self) -> Result<Vec<(AgentId, bool)>, KeyError> {
        let mut listed = Vec::with_capacity(self.entries.len());
        for one in &self.entries {
            let saved = on_entry(&one.entry, |entry| Ok(entry.read()?.is_some())).await?;
            listed.push((one.agent, saved));
        }
        Ok(listed)
    }

    fn entry(&self, agent: &str) -> Result<&Arc<dyn SecretStore>, KeyError> {
        let mut entries = self.entries.iter();
        let found = entries.find(|one| one.agent.name() == agent);
        Ok(&found.ok_or(KeyError::NotTaken)?.entry)
    }

    async fn change(
        &self,
        agent: &str,
        asker: Asked<'_>,
        [asked, done]: [KeyAction; 2],
        failed: fn(&'static str) -> KeyAction,
        act: impl FnOnce(&dyn SecretStore) -> Result<(), SecretUnavailable> + Send + 'static,
    ) -> Result<(), KeyError> {
        let _changing = self.changing.lock().await;
        let event = |action, had_one| KeyEvent {
            request: Some(asker.request.to_owned()),
            agent: agent.chars().take(32).collect(),
            action,
            had_one,
            thread: None,
            machine: None,
            by: asker.by.to_owned(),
        };
        let looked = async {
            let entry = self.entry(agent)?;
            let had_one = on_entry(entry, |entry| Ok(entry.read()?.is_some())).await?;
            Ok((entry, had_one))
        };
        let (entry, had_one) = match looked.await {
            Ok(found) => found,
            Err(error) => {
                self.note(event(failed(KeyError::word(error)), None), false)
                    .await?;
                return Err(error);
            }
        };
        self.note(event(asked, Some(had_one)), false).await?;
        let ended = on_entry(entry, act).await;
        let action = match ended {
            Ok(()) => done,
            Err(error) => failed(error.word()),
        };
        let kept = self.note(event(action, Some(had_one)), true).await;
        ended.and(kept)
    }

    pub async fn save(&self, agent: &str, key: KeyText, asked: Asked<'_>) -> Result<(), KeyError> {
        let saved = SavedKey {
            owner: asked.by.to_owned(),
            key: key.expose().to_owned(),
        };
        let actions = [KeyAction::SaveAsked, KeyAction::Saved];
        self.change(agent, asked, actions, KeyAction::SaveFailed, move |entry| {
            let bytes = serde_json::to_vec(&saved).map_err(|_| SecretUnavailable::Unavailable)?;
            entry.write(&Zeroizing::new(bytes))
        })
        .await
    }

    pub async fn forget(&self, agent: &str, asked: Asked<'_>) -> Result<(), KeyError> {
        let actions = [KeyAction::ForgetAsked, KeyAction::Forgotten];
        self.change(agent, asked, actions, KeyAction::ForgetFailed, |entry| {
            entry.delete()
        })
        .await
    }

    async fn allowed(&self, wanted: &KeyUse) -> Result<KeyText, KeyError> {
        let entry = self.entry(&wanted.agent)?;
        let bytes = on_entry(entry, |entry| entry.read()).await?;
        let bytes = bytes.ok_or(KeyError::NotSaved)?;
        let mut saved: SavedKey =
            serde_json::from_slice(&bytes).map_err(|_| KeyError::Unreadable)?;
        if !self.policy.may_use(&saved.owner, wanted) {
            return Err(KeyError::NotAllowed);
        }
        let key = Zeroizing::new(std::mem::take(&mut saved.key));
        KeyText::new(key).ok_or(KeyError::Unreadable)
    }

    pub async fn is_there(&self, wanted: &KeyUse) -> Result<(), KeyError> {
        match self.allowed(wanted).await {
            Ok(_) => Ok(()),
            Err(error) => Err(self.not_lent(wanted, error).await),
        }
    }

    pub async fn take(&self, wanted: &KeyUse) -> Result<KeyText, KeyError> {
        match self.allowed(wanted).await {
            Ok(key) => {
                self.note(used(wanted, KeyAction::Lent), false).await?;
                Ok(key)
            }
            Err(error) => Err(self.not_lent(wanted, error).await),
        }
    }

    async fn not_lent(&self, wanted: &KeyUse, error: KeyError) -> KeyError {
        let event = used(wanted, KeyAction::NotLent(error.word()));
        self.note(event, false).await.err().unwrap_or(error)
    }

    async fn note(&self, event: KeyEvent, done: bool) -> Result<(), KeyError> {
        note(self.audit.as_ref(), event, done).await
    }
}

fn used(wanted: &KeyUse, action: KeyAction) -> KeyEvent {
    KeyEvent {
        request: None,
        agent: wanted.agent.clone(),
        action,
        had_one: None,
        thread: Some(wanted.thread.clone()),
        machine: Some(wanted.machine.clone()),
        by: wanted.who.clone(),
    }
}

async fn note(audit: &dyn KeyAudit, event: KeyEvent, done: bool) -> Result<(), KeyError> {
    audit.record(event).await.map_err(|error| {
        tracing::error!(%error, "what happened to a key is not on record");
        KeyError::Unrecorded { done }
    })
}

pub trait KeysInMemory: Send + Sync {
    fn hold(&self, agent: AgentId, key: KeyText) -> bool;
}

#[async_trait]
pub trait AgentsHere: Send + Sync {
    async fn start_again_on_the_new_key(&self);
}

pub struct Borrowing {
    held: Arc<dyn KeysInMemory>,
    agents: Arc<dyn AgentsHere>,
    audit: Arc<dyn KeyAudit>,
}

impl Borrowing {
    pub fn new(
        held: Arc<dyn KeysInMemory>,
        agents: Arc<dyn AgentsHere>,
        audit: Arc<dyn KeyAudit>,
    ) -> Self {
        Self {
            held,
            agents,
            audit,
        }
    }

    pub async fn borrow(
        &self,
        agent: &str,
        key: KeyText,
        asked: Asked<'_>,
    ) -> Result<(), KeyError> {
        let event = |action| KeyEvent {
            request: Some(asked.request.to_owned()),
            agent: agent.chars().take(32).collect(),
            action,
            had_one: None,
            thread: None,
            machine: None,
            by: asked.by.to_owned(),
        };
        let audit = self.audit.as_ref();
        let known = AgentId::parse(agent).filter(|agent| takes_a_key(*agent));
        let Some(agent) = known else {
            let error = KeyError::NotTaken;
            note(audit, event(KeyAction::NotBorrowed(error.word())), false).await?;
            return Err(error);
        };
        note(audit, event(KeyAction::Borrowed), false).await?;
        if self.held.hold(agent, key) {
            self.agents.start_again_on_the_new_key().await;
        }
        Ok(())
    }
}
