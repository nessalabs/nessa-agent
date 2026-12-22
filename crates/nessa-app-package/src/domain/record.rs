use nessa_apps_core::record::{Cursor, MAX_RECORD_BYTES};

pub const MAX_RECORD_KEY_BYTES: usize = 256;
pub const MAX_RECORD_KEY_SEGMENTS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordInputError {
    Key,
    Prefix,
    Value,
    TooLarge,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordKey(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordPrefix(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordValue(String);

fn segment(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

impl RecordKey {
    pub fn new(key: impl Into<String>) -> Result<Self, RecordInputError> {
        let key = key.into();
        if key.len() <= MAX_RECORD_KEY_BYTES
            && key.split('/').count() <= MAX_RECORD_KEY_SEGMENTS
            && key.split('/').all(segment)
        {
            Ok(Self(key))
        } else {
            Err(RecordInputError::Key)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl RecordPrefix {
    pub fn new(prefix: impl Into<String>) -> Result<Self, RecordInputError> {
        let prefix = prefix.into();
        let named = prefix.is_empty()
            || prefix
                .strip_suffix('/')
                .is_some_and(|key| RecordKey::new(key).is_ok());
        if named {
            Ok(Self(prefix))
        } else {
            Err(RecordInputError::Prefix)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl RecordValue {
    pub fn new(json: impl Into<String>) -> Result<Self, RecordInputError> {
        let json = json.into();
        if json.len() > MAX_RECORD_BYTES as usize {
            return Err(RecordInputError::TooLarge);
        }
        serde_json::from_str::<serde_json::Value>(&json).map_err(|_| RecordInputError::Value)?;
        Ok(Self(json))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn bytes(&self) -> u32 {
        u32::try_from(self.0.len()).unwrap_or(u32::MAX)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordWriter {
    App,
    Agent { chat: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppRecord {
    pub key: String,
    pub json: String,
    pub revision: u64,
    pub writer: RecordWriter,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordPage {
    pub records: Vec<AppRecord>,
    pub cursor: Cursor,
    pub more: bool,
    pub restarted: bool,
}
