use std::fmt;

use zeroize::Zeroizing;

pub const MOST_KEPT: usize = 64;
pub const MOST_CHATS: usize = 16;

const LENGTHS: std::ops::RangeInclusive<usize> = 20..=2048;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecretName(String);

impl SecretName {
    pub const LONGEST: usize = 64;

    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let starts = name.as_bytes().first().is_some_and(u8::is_ascii_uppercase);
        let rest = name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
        (starts && rest && name.len() <= Self::LONGEST).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<SecretName> for String {
    fn from(name: SecretName) -> Self {
        name.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue(Zeroizing<String>);

impl SecretValue {
    pub fn new(value: Zeroizing<String>) -> Option<Self> {
        let printed = value.bytes().all(|byte| byte.is_ascii_graphic());
        (printed && LENGTHS.contains(&value.len())).then_some(Self(value))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn last_four(&self) -> &str {
        &self.0[self.0.len() - 4..]
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceName(String);

impl ServiceName {
    pub const LONGEST: usize = 64;

    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let shown = !name.trim().is_empty() && !name.chars().any(char::is_control);
        (shown && name.len() <= Self::LONGEST).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<ServiceName> for String {
    fn from(name: ServiceName) -> Self {
        name.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedSecret {
    pub owner: String,
    pub name: SecretName,
    pub service: Option<ServiceName>,
    pub value: SecretValue,
    pub chats: Vec<String>,
    pub ends_at_ms: Option<u64>,
}

impl NamedSecret {
    fn has_ended(&self, now_ms: u64) -> bool {
        self.ends_at_ms.is_some_and(|end| end <= now_ms)
    }

    fn give_to(&mut self, chat: &str) {
        self.chats.retain(|one| one != chat);
        self.chats.push(chat.to_owned());
        let old = self.chats.len().saturating_sub(MOST_CHATS);
        self.chats.drain(..old);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPut {
    NameTaken,
    Full,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ring(Vec<NamedSecret>);

impl From<Vec<NamedSecret>> for Ring {
    fn from(kept: Vec<NamedSecret>) -> Self {
        Self(kept)
    }
}

impl Ring {
    pub fn iter(&self) -> impl Iterator<Item = &NamedSecret> {
        self.0.iter()
    }

    pub fn find(&self, owner: &str, name: &SecretName) -> Option<&NamedSecret> {
        self.0
            .iter()
            .find(|one| one.owner == owner && one.name == *name)
    }

    pub fn put(&mut self, mut new: NamedSecret) -> Result<(), NotPut> {
        let mut same = self.0.iter_mut();
        let same = same.find(|one| one.owner == new.owner && one.name == new.name);
        if let Some(kept) = same {
            if kept.value != new.value {
                return Err(NotPut::NameTaken);
            }
            for chat in &new.chats {
                kept.give_to(chat);
            }
            kept.ends_at_ms = kept.ends_at_ms.max(new.ends_at_ms);
            return Ok(());
        }
        if self.0.len() >= MOST_KEPT {
            return Err(NotPut::Full);
        }
        for chat in std::mem::take(&mut new.chats) {
            new.give_to(&chat);
        }
        self.0.push(new);
        Ok(())
    }

    pub fn give(&mut self, owner: &str, name: &SecretName, chat: &str) -> bool {
        let mut kept = self.0.iter_mut();
        let kept = kept.find(|one| one.owner == owner && one.name == *name);
        kept.map(|one| one.give_to(chat)).is_some()
    }

    pub fn replace(&mut self, owner: &str, name: &SecretName, value: SecretValue) -> bool {
        let mut kept = self.0.iter_mut();
        let kept = kept.find(|one| one.owner == owner && one.name == *name);
        kept.map(|one| one.value = value).is_some()
    }

    pub fn revoke(&mut self, owner: &str, name: &SecretName, chat: &str) -> bool {
        let mut kept = self.0.iter_mut();
        let kept = kept.find(|one| one.owner == owner && one.name == *name);
        kept.map(|one| one.chats.retain(|given| given != chat))
            .is_some()
    }

    pub fn remove(&mut self, owner: &str, name: &SecretName) -> Option<NamedSecret> {
        let mut kept = self.0.iter();
        let at = kept.position(|one| one.owner == owner && one.name == *name)?;
        Some(self.0.remove(at))
    }

    pub fn split_ended(&mut self, now_ms: u64) -> Vec<NamedSecret> {
        let kept = std::mem::take(&mut self.0).into_iter();
        let (ended, kept) = kept.partition(|one| one.has_ended(now_ms));
        self.0 = kept;
        ended
    }

    pub fn settle(&mut self, owner: &str, name: &SecretName, planned: &Ring, now_ms: u64) {
        let mut planned = planned.0.iter();
        let planned = planned.find(|one| one.owner == owner && one.name == *name);
        if planned.is_some_and(|one| one.has_ended(now_ms)) {
            return;
        }
        let mut kept = self.0.iter();
        let at = kept.position(|one| one.owner == owner && one.name == *name);
        match (at, planned.cloned()) {
            (Some(at), Some(planned)) => self.0[at] = planned,
            (None, Some(planned)) => self.0.push(planned),
            (Some(at), None) => drop(self.0.remove(at)),
            (None, None) => {}
        }
    }

    pub fn remove_ended(&mut self, owner: &str, name: &SecretName, now_ms: u64) {
        self.0
            .retain(|one| one.owner != owner || one.name != *name || !one.has_ended(now_ms));
    }
}
