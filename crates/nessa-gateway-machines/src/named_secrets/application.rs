use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use tokio::sync::Mutex as AsyncMutex;

use super::domain::{NamedSecret, NotPut, Ring, SecretName, SecretValue, ServiceName, MOST_KEPT};

pub const MOST_LISTED: usize = 128;
const _: () = assert!(MOST_LISTED == 2 * MOST_KEPT);
pub const HELD_FOR_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretError {
    NameTaken,
    NotFound,
    LimitReached,
    NotAllowed,
    PolicyUnavailable,
    Unreadable,
    VaultLocked,
    StorageUnavailable,
    Unrecorded { done: bool },
}

impl SecretError {
    pub const fn word(self) -> &'static str {
        match self {
            Self::NameTaken => "name_taken",
            Self::NotFound => "not_found",
            Self::LimitReached => "limit_reached",
            Self::NotAllowed => "not_allowed",
            Self::PolicyUnavailable => "policy_unavailable",
            Self::Unreadable => "unreadable",
            Self::VaultLocked => "vault_locked",
            Self::StorageUnavailable => "storage_unavailable",
            Self::Unrecorded { .. } => "unrecorded",
        }
    }
}

impl From<NotPut> for SecretError {
    fn from(problem: NotPut) -> Self {
        match problem {
            NotPut::NameTaken => Self::NameTaken,
            NotPut::Full => Self::LimitReached,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptIn {
    Memory,
    Vault,
}

impl KeptIn {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Vault => "vault",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        [Self::Memory, Self::Vault]
            .into_iter()
            .find(|one| one.word() == word)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretAct {
    Keep,
    Give,
    Replace,
    Revoke,
    Delete,
    Use,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Asked,
    Done,
    Failed(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretCause {
    PersonAsked,
    AgentCalledTool,
    TimeWasUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretEvent {
    pub act: SecretAct,
    pub progress: Progress,
    pub cause: SecretCause,
    pub request: String,
    pub name: SecretName,
    pub before: Option<Vec<KeptIn>>,
    pub keep_in: Option<KeptIn>,
    pub chat: Option<String>,
    pub by: String,
    pub policies: Option<Vec<String>>,
}

#[async_trait]
pub trait SecretAudit: Send + Sync {
    async fn record(&self, event: SecretEvent) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedUse {
    pub owner: String,
    pub given_to: Vec<String>,
    pub name: SecretName,
    pub who: String,
    pub chat: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseDecision {
    pub allowed: bool,
    pub policies: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretPolicyUnavailable;

pub trait SecretUsePolicyEvaluator: Send + Sync {
    fn may_use(&self, wanted: &WantedUse) -> Result<UseDecision, SecretPolicyUnavailable>;
}

#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub request: &'a str,
    pub by: &'a str,
}

#[derive(Clone, Debug)]
pub struct NewSecret {
    pub name: SecretName,
    pub value: SecretValue,
    pub service: Option<ServiceName>,
    pub chat: String,
    pub keep_in: KeptIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub name: SecretName,
    pub service: Option<ServiceName>,
    pub last_four: String,
    pub kept_in: KeptIn,
    pub ends_at_ms: Option<u64>,
    pub in_chat: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub items: Vec<Shown>,
    pub vault_locked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Turn<'a> {
    pub request: &'a str,
    pub who: &'a str,
    pub chat: &'a str,
}

pub trait RingStore: Send + Sync {
    fn read(&self) -> Result<Ring, SecretError>;
    fn write(&self, ring: &Ring) -> Result<(), SecretError>;
}

pub struct NamedSecrets {
    saved: Arc<dyn RingStore>,
    held: Mutex<Ring>,
    policy: Arc<dyn SecretUsePolicyEvaluator>,
    audit: Arc<dyn SecretAudit>,
    clock: Arc<dyn Clock>,
    changing: AsyncMutex<()>,
    ending: AsyncMutex<()>,
}

struct Rings {
    held: Ring,
    vault: Option<Ring>,
}

impl Rings {
    fn places(&self, owner: &str, name: &SecretName) -> Vec<KeptIn> {
        let vault = self.vault.as_ref();
        let mut places = Vec::new();
        if self.held.find(owner, name).is_some() {
            places.push(KeptIn::Memory);
        }
        if vault.is_some_and(|ring| ring.find(owner, name).is_some()) {
            places.push(KeptIn::Vault);
        }
        places
    }

    fn copies(&self) -> impl Iterator<Item = (&NamedSecret, KeptIn)> {
        let held = self.held.iter().map(|one| (one, KeptIn::Memory));
        let saved = self.vault.iter().flat_map(Ring::iter);
        held.chain(saved.map(|one| (one, KeptIn::Vault)))
    }
}

impl NamedSecrets {
    pub fn new(
        saved: Arc<dyn RingStore>,
        policy: Arc<dyn SecretUsePolicyEvaluator>,
        audit: Arc<dyn SecretAudit>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            saved,
            held: Mutex::default(),
            policy,
            audit,
            clock,
            changing: AsyncMutex::new(()),
            ending: AsyncMutex::new(()),
        }
    }

    async fn rings(&self) -> Result<Rings, SecretError> {
        let saved = self.saved.clone();
        let read = nessa_telemetry::blocking(move || saved.read()).await;
        let vault = match read.unwrap_or(Err(SecretError::StorageUnavailable)) {
            Ok(ring) => Some(ring),
            Err(SecretError::VaultLocked) => None,
            Err(problem) => return Err(problem),
        };
        Ok(Rings {
            held: self.held_now().await,
            vault,
        })
    }

    async fn held_now(&self) -> Ring {
        let _ending = self.ending.lock().await;
        let now_ms = self.clock.unix_milliseconds();
        let mut held = self.held().clone();
        for ended in held.split_ended(now_ms) {
            if self.note(ended_by_time(&ended), true).await.is_ok() {
                self.held().remove_ended(&ended.owner, &ended.name, now_ms);
            }
        }
        held
    }

    fn held(&self) -> MutexGuard<'_, Ring> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn save(&self, ring: &Ring) -> Result<(), SecretError> {
        let (saved, ring) = (self.saved.clone(), ring.clone());
        let written = nessa_telemetry::blocking(move || saved.write(&ring)).await;
        written.unwrap_or(Err(SecretError::StorageUnavailable))
    }

    pub async fn list(&self, owner: &str, chat: Option<&str>) -> Result<Listing, SecretError> {
        let rings = self.rings().await?;
        let mut items: Vec<Shown> = Vec::new();
        for (one, _) in rings.copies().filter(|(one, _)| one.owner == owner) {
            if items.iter().any(|shown| shown.name == one.name) {
                continue;
            }
            let Some((kept, kept_in, allowed)) = self.chosen(&rings, owner, &one.name, chat) else {
                continue;
            };
            items.push(Shown {
                name: kept.name.clone(),
                service: kept.service.clone(),
                last_four: kept.value.last_four().to_owned(),
                kept_in,
                ends_at_ms: kept.ends_at_ms,
                in_chat: chat.map(|_| allowed),
            });
        }
        Ok(Listing {
            items,
            vault_locked: rings.vault.is_none(),
        })
    }

    fn chosen<'a>(
        &self,
        rings: &'a Rings,
        owner: &str,
        name: &SecretName,
        chat: Option<&str>,
    ) -> Option<(&'a NamedSecret, KeptIn, bool)> {
        let copies = || {
            let copies = rings.copies();
            copies.filter(|(one, _)| one.owner == owner && one.name == *name)
        };
        let may_use = |one: &NamedSecret| {
            chat.is_some_and(|chat| {
                let decided = self.decide(one, owner, chat);
                decided.is_ok_and(|told| told.allowed)
            })
        };
        copies()
            .find(|(one, _)| may_use(one))
            .map(|(one, place)| (one, place, true))
            .or_else(|| copies().next().map(|(one, place)| (one, place, false)))
    }

    async fn change(
        &self,
        asked: Asked<'_>,
        event: SecretEvent,
        plan: impl FnOnce(&mut Rings) -> Result<Option<KeptIn>, SecretError>,
    ) -> Result<(), SecretError> {
        let _changing = self.changing.lock().await;
        let mut event = event;
        let at = |event: &SecretEvent, progress, before: Option<Vec<KeptIn>>| SecretEvent {
            progress,
            before,
            ..event.clone()
        };
        let mut before = None;
        let planned = match self.rings().await {
            Err(error) => Err(error),
            Ok(mut rings) => {
                before = Some(rings.places(asked.by, &event.name));
                let vault = rings.vault.clone();
                plan(&mut rings).map(|place| {
                    event.keep_in = place.or(event.keep_in);
                    (rings, vault)
                })
            }
        };
        let (rings, vault) = match planned {
            Ok(planned) => planned,
            Err(error) => {
                self.note(at(&event, Progress::Failed(error.word()), before), false)
                    .await?;
                return Err(error);
            }
        };
        self.note(at(&event, Progress::Asked, before.clone()), false)
            .await?;
        let saved = match &rings.vault {
            Some(ring) if rings.vault != vault => self.save(ring).await,
            _ => Ok(()),
        };
        if saved.is_ok() {
            let mut held = self.held();
            let now_ms = self.clock.unix_milliseconds();
            held.settle(asked.by, &event.name, &rings.held, now_ms);
        }
        let ended = saved.map_or_else(|error| Progress::Failed(error.word()), |()| Progress::Done);
        let noted = self.note(at(&event, ended, before), true).await;
        saved.and(noted)
    }

    pub async fn keep(&self, new: NewSecret, asked: Asked<'_>) -> Result<(), SecretError> {
        let event = SecretEvent {
            act: SecretAct::Keep,
            keep_in: Some(new.keep_in),
            chat: Some(new.chat.clone()),
            ..by_person(asked, &new.name)
        };
        let ends_at_ms = self.clock.unix_milliseconds().saturating_add(HELD_FOR_MS);
        self.change(asked, event, |rings| {
            let mut kept = NamedSecret {
                owner: asked.by.to_owned(),
                name: new.name,
                service: new.service,
                value: new.value,
                chats: vec![new.chat],
                ends_at_ms: None,
            };
            let held = rings.held.find(asked.by, &kept.name);
            if held.is_some_and(|held| held.value != kept.value) {
                return Err(SecretError::NameTaken);
            }
            let saved = rings.vault.as_ref();
            let saved = saved.is_some_and(|ring| ring.find(asked.by, &kept.name).is_some());
            if new.keep_in == KeptIn::Memory && (held.is_some() || !saved) {
                kept.ends_at_ms = Some(ends_at_ms);
                rings.held.put(kept)?;
                return Ok(None);
            }
            let vault = rings.vault.as_mut().ok_or(SecretError::VaultLocked)?;
            if let Some(held) = held {
                kept.chats.splice(0..0, held.chats.iter().cloned());
            }
            let name = kept.name.clone();
            vault.put(kept)?;
            rings.held.remove(asked.by, &name);
            Ok(None)
        })
        .await
    }

    pub async fn give(
        &self,
        name: &SecretName,
        chat: &str,
        asked: Asked<'_>,
    ) -> Result<(), SecretError> {
        let event = SecretEvent {
            act: SecretAct::Give,
            chat: Some(chat.to_owned()),
            ..by_person(asked, name)
        };
        self.change(asked, event, |rings| {
            if rings.held.give(asked.by, name, chat) {
                return Ok(None);
            }
            let vault = rings.vault.as_mut().ok_or(SecretError::VaultLocked)?;
            let given = vault.give(asked.by, name, chat);
            given.then_some(None).ok_or(SecretError::NotFound)
        })
        .await
    }

    pub async fn replace(
        &self,
        name: &SecretName,
        value: SecretValue,
        chat: Option<&str>,
        asked: Asked<'_>,
    ) -> Result<(), SecretError> {
        let event = SecretEvent {
            act: SecretAct::Replace,
            chat: chat.map(str::to_owned),
            ..by_person(asked, name)
        };
        self.change(asked, event, |rings| {
            let chosen = self.chosen(rings, asked.by, name, chat);
            let place = chosen.map(|(_, place, _)| place);
            let ring = match (place, rings.vault.as_mut()) {
                (Some(KeptIn::Memory), _) => &mut rings.held,
                (_, Some(vault)) => vault,
                (_, None) => return Err(SecretError::VaultLocked),
            };
            let replaced = ring.replace(asked.by, name, value);
            replaced.then_some(place).ok_or(SecretError::NotFound)
        })
        .await
    }

    pub async fn revoke(
        &self,
        name: &SecretName,
        chat: &str,
        asked: Asked<'_>,
    ) -> Result<(), SecretError> {
        let event = SecretEvent {
            act: SecretAct::Revoke,
            chat: Some(chat.to_owned()),
            ..by_person(asked, name)
        };
        self.change(asked, event, |rings| {
            let held = rings.held.revoke(asked.by, name, chat);
            let saved = match rings.vault.as_mut() {
                Some(vault) => vault.revoke(asked.by, name, chat),
                None if held => false,
                None => return Err(SecretError::VaultLocked),
            };
            (held || saved).then_some(None).ok_or(SecretError::NotFound)
        })
        .await
    }

    pub async fn delete(&self, name: &SecretName, asked: Asked<'_>) -> Result<(), SecretError> {
        let event = SecretEvent {
            act: SecretAct::Delete,
            ..by_person(asked, name)
        };
        self.change(asked, event, |rings| {
            if rings.held.remove(asked.by, name).is_some() {
                return Ok(None);
            }
            let vault = rings.vault.as_mut().ok_or(SecretError::VaultLocked)?;
            let removed = vault.remove(asked.by, name);
            removed.map(|_| None).ok_or(SecretError::NotFound)
        })
        .await
    }

    fn decide(
        &self,
        kept: &NamedSecret,
        who: &str,
        chat: &str,
    ) -> Result<UseDecision, SecretError> {
        let wanted = WantedUse {
            owner: kept.owner.clone(),
            given_to: kept.chats.clone(),
            name: kept.name.clone(),
            who: who.to_owned(),
            chat: chat.to_owned(),
        };
        self.policy
            .may_use(&wanted)
            .map_err(|SecretPolicyUnavailable| SecretError::PolicyUnavailable)
    }

    pub async fn usable(&self, turn: Turn<'_>) -> Result<(Vec<Shown>, bool), SecretError> {
        let rings = self.rings().await?;
        let mut usable: Vec<Shown> = Vec::new();
        for (kept, kept_in) in rings.copies() {
            let listed = usable.iter().any(|one| one.name == kept.name);
            if !listed && self.decide(kept, turn.who, turn.chat)?.allowed {
                usable.push(Shown {
                    name: kept.name.clone(),
                    service: kept.service.clone(),
                    last_four: kept.value.last_four().to_owned(),
                    kept_in,
                    ends_at_ms: kept.ends_at_ms,
                    in_chat: Some(true),
                });
            }
        }
        Ok((usable, rings.vault.is_none()))
    }

    async fn looked_up(
        &self,
        name: &SecretName,
        turn: Turn<'_>,
        policies: &mut Option<Vec<String>>,
    ) -> Result<SecretValue, SecretError> {
        let rings = self.rings().await?;
        let of = |ring: &Ring| {
            let own = ring.find(turn.who, name);
            own.or_else(|| ring.iter().find(|one| one.name == *name))
                .cloned()
        };
        let candidates = [of(&rings.held), rings.vault.as_ref().and_then(of)];
        let mut refused = match rings.vault {
            Some(_) => SecretError::NotFound,
            None => SecretError::VaultLocked,
        };
        for kept in candidates.into_iter().flatten() {
            let decision = self.decide(&kept, turn.who, turn.chat)?;
            *policies = Some(decision.policies);
            if decision.allowed {
                return Ok(kept.value);
            }
            if rings.vault.is_some() {
                refused = SecretError::NotAllowed;
            }
        }
        Err(refused)
    }

    pub async fn take(
        &self,
        name: &SecretName,
        turn: Turn<'_>,
    ) -> Result<SecretValue, SecretError> {
        let mut policies = None;
        let found = self.looked_up(name, turn, &mut policies).await;
        let progress = match &found {
            Ok(_) => Progress::Asked,
            Err(error) => Progress::Failed(error.word()),
        };
        self.note(by_agent(turn, name, progress, policies), false)
            .await?;
        found
    }

    pub async fn used(
        &self,
        name: &SecretName,
        turn: Turn<'_>,
        ended: Result<(), &'static str>,
    ) -> Result<(), SecretError> {
        let progress = ended.map_or_else(Progress::Failed, |()| Progress::Done);
        self.note(by_agent(turn, name, progress, None), true).await
    }

    async fn note(&self, event: SecretEvent, done: bool) -> Result<(), SecretError> {
        self.audit.record(event).await.map_err(|error| {
            tracing::error!(%error, "what happened to a named key is not on record");
            SecretError::Unrecorded { done }
        })
    }
}

fn by_person(asked: Asked<'_>, name: &SecretName) -> SecretEvent {
    SecretEvent {
        act: SecretAct::Keep,
        progress: Progress::Asked,
        cause: SecretCause::PersonAsked,
        request: asked.request.to_owned(),
        name: name.clone(),
        before: None,
        keep_in: None,
        chat: None,
        by: asked.by.to_owned(),
        policies: None,
    }
}

fn ended_by_time(ended: &NamedSecret) -> SecretEvent {
    SecretEvent {
        act: SecretAct::End,
        progress: Progress::Done,
        cause: SecretCause::TimeWasUp,
        request: format!("ended-at-{}", ended.ends_at_ms.unwrap_or_default()),
        name: ended.name.clone(),
        before: Some(vec![KeptIn::Memory]),
        keep_in: None,
        chat: None,
        by: ended.owner.clone(),
        policies: None,
    }
}

fn by_agent(
    turn: Turn<'_>,
    name: &SecretName,
    progress: Progress,
    policies: Option<Vec<String>>,
) -> SecretEvent {
    SecretEvent {
        act: SecretAct::Use,
        progress,
        cause: SecretCause::AgentCalledTool,
        request: turn.request.to_owned(),
        name: name.clone(),
        before: None,
        keep_in: None,
        chat: Some(turn.chat.to_owned()),
        by: turn.who.to_owned(),
        policies,
    }
}
