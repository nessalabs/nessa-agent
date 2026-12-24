use std::{fmt, sync::Arc};

use async_trait::async_trait;
use nessa_types::agents::{vendors::compiled, AgentCredentialKind, AgentId};
use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use zeroize::{Zeroize, Zeroizing};

const SHORTEST_KEY: usize = 32;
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
    PolicyUnavailable,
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
            Self::PolicyUnavailable => "policy_unavailable",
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
    LendAsked,
    Lent,
    LendFailed(&'static str),
    NotLent(&'static str),
    Borrowed,
    NotBorrowed(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub request: &'a str,
    pub by: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCause {
    Asked,
    ThreadPlaced,
    MessageStarted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Before {
    Nothing,
    SavedBy(String),
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub cause: KeyCause,
    pub request: Option<String>,
    pub agent: String,
    pub action: KeyAction,
    pub before: Option<Before>,
    pub thread: Option<String>,
    pub machine: Option<String>,
    pub by: String,
    pub policies: Option<Vec<String>>,
}

#[async_trait]
pub trait KeyAudit: Send + Sync {
    async fn record(&self, event: KeyEvent) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyUse {
    pub cause: KeyCause,
    pub thread: String,
    pub machine: Option<String>,
    pub made_for_it: bool,
    pub agent: String,
    pub who: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyDecision {
    pub allowed: bool,
    pub policies: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPolicyUnavailable;

pub trait AwayKeyPolicyEvaluator: Send + Sync {
    fn may_use(&self, owner: &str, wanted: &KeyUse) -> Result<KeyDecision, KeyPolicyUnavailable>;
}

pub struct KeyEntry {
    pub agent: AgentId,
    pub entry: Arc<dyn SecretStore>,
}

#[derive(Serialize, Deserialize)]
struct SavedKey {
    id: String,
    owner: String,
    key: String,
}

impl SavedKey {
    fn read(bytes: &[u8]) -> Result<Self, KeyError> {
        serde_json::from_slice(bytes).map_err(|_| KeyError::Unreadable)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct TakenKey {
    pub id: String,
    pub key: KeyText,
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
    policy: Arc<dyn AwayKeyPolicyEvaluator>,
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
        policy: Arc<dyn AwayKeyPolicyEvaluator>,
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
        let event = |action, before| KeyEvent {
            cause: KeyCause::Asked,
            policies: None,
            request: Some(asker.request.to_owned()),
            agent: agent.chars().take(32).collect(),
            action,
            before,
            thread: None,
            machine: None,
            by: asker.by.to_owned(),
        };
        let looked = async {
            let entry = self.entry(agent)?;
            let before = match on_entry(entry, |entry| entry.read()).await? {
                None => Before::Nothing,
                Some(bytes) => match SavedKey::read(&bytes) {
                    Ok(saved) => Before::SavedBy(saved.owner.clone()),
                    Err(_) => Before::Unreadable,
                },
            };
            Ok((entry, before))
        };
        let (entry, before) = match looked.await {
            Ok(found) => found,
            Err(error) => {
                self.note(event(failed(KeyError::word(error)), None), false)
                    .await?;
                return Err(error);
            }
        };
        self.note(event(asked, Some(before.clone())), false).await?;
        let ended = on_entry(entry, act).await;
        let action = match ended {
            Ok(()) => done,
            Err(error) => failed(error.word()),
        };
        let kept = self.note(event(action, Some(before)), true).await;
        ended.and(kept)
    }

    pub async fn save(&self, agent: &str, key: KeyText, asked: Asked<'_>) -> Result<(), KeyError> {
        let saved = SavedKey {
            id: uuid::Uuid::new_v4().to_string(),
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

    async fn allowed(&self, wanted: &KeyUse) -> Result<(TakenKey, KeyEvent), KeyError> {
        let mut policies = None;
        match self.looked_up(wanted, &mut policies).await {
            Ok(taken) => Ok((taken, used(wanted, KeyAction::LendAsked, policies))),
            Err(error) => {
                let event = used(wanted, KeyAction::NotLent(error.word()), policies);
                self.note(event, false).await?;
                Err(error)
            }
        }
    }

    async fn looked_up(
        &self,
        wanted: &KeyUse,
        policies: &mut Option<Vec<String>>,
    ) -> Result<TakenKey, KeyError> {
        let entry = self.entry(&wanted.agent)?;
        let bytes = on_entry(entry, |entry| entry.read()).await?;
        let bytes = bytes.ok_or(KeyError::NotSaved)?;
        let mut saved = SavedKey::read(&bytes)?;
        let decision = self.policy.may_use(&saved.owner, wanted);
        let decision = decision.map_err(|KeyPolicyUnavailable| KeyError::PolicyUnavailable)?;
        *policies = Some(decision.policies);
        if !decision.allowed {
            return Err(KeyError::NotAllowed);
        }
        let key = Zeroizing::new(std::mem::take(&mut saved.key));
        let key = KeyText::new(key).ok_or(KeyError::Unreadable)?;
        Ok(TakenKey {
            id: saved.id.clone(),
            key,
        })
    }

    pub async fn is_there(&self, wanted: &KeyUse) -> Result<(), KeyError> {
        self.allowed(wanted).await.map(|_| ())
    }

    pub async fn take(&self, wanted: &KeyUse) -> Result<TakenKey, KeyError> {
        let (taken, event) = self.allowed(wanted).await?;
        self.note(event, false).await?;
        Ok(taken)
    }

    pub async fn lent(
        &self,
        wanted: &KeyUse,
        ended: Result<(), &'static str>,
    ) -> Result<(), KeyError> {
        let action = ended.map_or_else(KeyAction::LendFailed, |()| KeyAction::Lent);
        self.note(used(wanted, action, None), true).await
    }

    async fn note(&self, event: KeyEvent, done: bool) -> Result<(), KeyError> {
        note(self.audit.as_ref(), event, done).await
    }
}

fn used(wanted: &KeyUse, action: KeyAction, policies: Option<Vec<String>>) -> KeyEvent {
    KeyEvent {
        cause: wanted.cause,
        policies,
        request: None,
        agent: wanted.agent.clone(),
        action,
        before: None,
        thread: Some(wanted.thread.clone()),
        machine: wanted.machine.clone(),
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
    fn hold(&self, agent: AgentId, key: KeyText);
}

pub trait AgentsHere: Send + Sync {
    fn look_whether_they_are_signed_in(&self);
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
            cause: KeyCause::Asked,
            policies: None,
            request: Some(asked.request.to_owned()),
            agent: agent.chars().take(32).collect(),
            action,
            before: None,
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
        self.held.hold(agent, key);
        self.agents.look_whether_they_are_signed_in();
        Ok(())
    }
}
