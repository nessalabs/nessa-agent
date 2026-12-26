use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const MOST_KEPT: usize = 64;
pub const MOST_CHATS: usize = 16;
const LONGEST_NAME: usize = 64;
const LONGEST_SERVICE: usize = 64;
const LENGTHS: std::ops::RangeInclusive<usize> = 20..=2048;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SecretName(String);

impl SecretName {
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let starts = name.as_bytes().first().is_some_and(u8::is_ascii_uppercase);
        let rest = name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
        (starts && rest && name.len() <= LONGEST_NAME).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SecretName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name).ok_or("not a secret's name")
    }
}

impl From<SecretName> for String {
    fn from(name: SecretName) -> Self {
        name.0
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Zeroizing<String>")]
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

impl TryFrom<Zeroizing<String>> for SecretValue {
    type Error = &'static str;

    fn try_from(value: Zeroizing<String>) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("not a secret's value")
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue(..)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ServiceName(String);

impl ServiceName {
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        let shown = !name.trim().is_empty() && !name.chars().any(char::is_control);
        (shown && name.len() <= LONGEST_SERVICE).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServiceName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name).ok_or("not a service's name")
    }
}

impl From<ServiceName> for String {
    fn from(name: ServiceName) -> Self {
        name.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedSecret {
    pub owner: String,
    pub name: SecretName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<ServiceName>,
    pub value: SecretValue,
    pub chats: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
}

impl NamedSecret {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ring(Vec<NamedSecret>);

impl Ring {
    pub fn iter(&self) -> impl Iterator<Item = &NamedSecret> {
        self.0.iter()
    }

    pub fn find(&self, owner: &str, name: &SecretName) -> Option<&NamedSecret> {
        self.0
            .iter()
            .find(|one| one.owner == owner && one.name == *name)
    }

    pub fn put(&mut self, new: NamedSecret) -> Result<(), NotPut> {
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
        self.0.push(new);
        Ok(())
    }

    pub fn give(&mut self, owner: &str, name: &SecretName, chat: &str) -> bool {
        let mut kept = self.0.iter_mut();
        let kept = kept.find(|one| one.owner == owner && one.name == *name);
        kept.map(|one| one.give_to(chat)).is_some()
    }

    pub fn remove(&mut self, owner: &str, name: &SecretName) -> Option<NamedSecret> {
        let mut kept = self.0.iter();
        let at = kept.position(|one| one.owner == owner && one.name == *name)?;
        Some(self.0.remove(at))
    }

    pub fn drop_ended(&mut self, now_ms: u64) {
        self.0
            .retain(|one| one.ends_at_ms.is_none_or(|end| now_ms < end));
    }
}
