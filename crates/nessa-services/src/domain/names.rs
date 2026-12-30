use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAName;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceId(String);

impl ServiceId {
    pub fn mint() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    pub fn read(text: &str) -> Result<Self, NotAName> {
        let id = uuid::Uuid::try_parse(text).map_err(|_| NotAName)?;
        let plain = id.to_string();
        (plain == text).then_some(Self(plain)).ok_or(NotAName)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceName(String);

impl ServiceName {
    pub const MAX_CHARACTERS: usize = 40;

    pub fn new(text: &str) -> Result<Self, NotAName> {
        let fits = (1..=Self::MAX_CHARACTERS).contains(&text.chars().count());
        let plain = text.trim() == text && !text.chars().any(char::is_control);
        (fits && plain)
            .then(|| Self(text.to_owned()))
            .ok_or(NotAName)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ServiceCommand(String);

impl ServiceCommand {
    pub const MAX_BYTES: usize = 8 * 1024;

    pub fn new(text: &str) -> Result<Self, NotAName> {
        let fits = text.len() <= Self::MAX_BYTES && !text.trim().is_empty();
        (fits && !text.contains('\0'))
            .then(|| Self(text.to_owned()))
            .ok_or(NotAName)
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ServiceCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServiceCommand({} bytes)", self.0.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port(u16);

impl Port {
    pub fn new(number: u16) -> Result<Self, NotAName> {
        (number != 0).then_some(Self(number)).ok_or(NotAName)
    }

    pub fn number(self) -> u16 {
        self.0
    }
}
