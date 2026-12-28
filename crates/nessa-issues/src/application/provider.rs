use super::StoreError;
use crate::domain::{IssueId, ProjectId};
use nessa_auth_ports::domain::Owner;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProviderAction {
    Close,
    Reviews,
}

#[derive(Clone)]
pub struct Binding {
    pub owner: Owner,
    pub project: ProjectId,
    pub registration: Uuid,
    pub version: u64,
}

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub cursor: Option<String>,
    pub more: bool,
    pub revision: u64,
    pub descriptors: BTreeMap<String, Descriptor>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    #[serde(default)]
    pub kind: ContentKind,
    pub id: String,
    pub active: Option<Address>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub item: String,
    pub version: String,
}

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum ContentKind {
    #[default]
    Issue,
    Review,
}

pub struct ShareablePage {
    pub changes: Vec<(String, Option<(ContentKind, Address)>)>,
    pub cursor: String,
    pub more: bool,
    pub operation: Uuid,
    pub credential_id: String,
}

impl Checkpoint {
    pub(crate) fn advance(&mut self, page: ShareablePage) -> Result<(), StoreError> {
        if self.cursor.as_ref() == Some(&page.cursor) && (page.more || !page.changes.is_empty()) {
            return Err(StoreError::Unavailable);
        }
        for (handle, active) in page.changes {
            let Some((kind, address)) = active else {
                if let Some(entry) = self.descriptors.get_mut(&handle) {
                    entry.active = None;
                }
                continue;
            };
            let entry = self
                .descriptors
                .entry(handle)
                .or_insert_with(|| Descriptor {
                    id: IssueId::mint().as_str().to_owned(),
                    kind,
                    active: None,
                });
            if entry.kind != kind {
                return Err(StoreError::Unavailable);
            }
            entry.active = Some(address);
            if self.descriptors.len() > 32 {
                return Err(StoreError::Unavailable);
            }
        }
        let mut addresses = std::collections::HashSet::new();
        for value in self.descriptors.values().filter_map(|d| d.active.as_ref()) {
            if !addresses.insert(&value.item) {
                return Err(StoreError::Unavailable);
            }
        }
        self.cursor = Some(page.cursor);
        self.more = page.more;
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(StoreError::Unavailable)?;
        Ok(())
    }
}
