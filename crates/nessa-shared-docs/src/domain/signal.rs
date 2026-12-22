use nessa_cloud_sealing::{from_text, to_text};
use nessa_docs::domain::WriterId;
use serde::{Deserialize, Serialize};
use std::ops::Deref;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct Written {
    writer: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
    at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub writer: WriterId,
    pub name: Option<String>,
    pub at: Option<Vec<u8>>,
}

impl Cursor {
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let written = Written {
            writer: self.writer.get(),
            name: self.name.clone(),
            agent: None,
            at: self.at.as_deref().map(to_text),
        };
        serde_json::to_vec(&written).unwrap_or_default()
    }

    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let written: Written = serde_json::from_slice(bytes).ok()?;
        let at = match written.at {
            Some(at) => Some(from_text(&at).ok()?.deref().to_vec()),
            None => None,
        };
        Some(Self {
            writer: WriterId::new(written.writer),
            name: written.name,
            at,
        })
    }
}
