#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod places;
mod reading;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use async_trait::async_trait;
use nessa_definitions::application::{Elsewhere, Lying, NotRead, Places};
use nessa_definitions::domain::{Place, Source};
use nessa_types::agents::AgentId;

pub type Process = BTreeMap<OsString, OsString>;

#[derive(Clone, Debug, Default)]
pub struct AgentFolders {
    pub claude: Option<PathBuf>,
    pub codex: Option<PathBuf>,
    pub shared: Option<PathBuf>,
}

impl AgentFolders {
    pub fn of(process: &Process, account: fn(AgentId, &Process) -> Option<PathBuf>) -> Self {
        let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let home = process.get(OsStr::new(home)).map(PathBuf::from);
        Self {
            claude: account(AgentId::CLAUDE, process),
            codex: account(AgentId::CODEX, process),
            shared: home.map(|home| home.join(".agents")),
        }
    }

    fn folder(&self, source: Source) -> Option<&PathBuf> {
        match source {
            Source::Claude => self.claude.as_ref(),
            Source::Codex => self.codex.as_ref(),
            Source::Shared => self.shared.as_ref(),
        }
    }
}

#[async_trait]
impl Elsewhere for AgentFolders {
    async fn places(&self) -> Places {
        let folders = self.clone();
        let found = nessa_telemetry::blocking(move || places::all(&folders)).await;
        match found {
            Ok(found) => Places {
                found: found.places.into_iter().map(|(place, _)| place).collect(),
                unread: found.unread,
            },
            Err(why) => {
                tracing::warn!(%why, "the folders of Claude and Codex could not be read");
                Places {
                    found: Vec::new(),
                    unread: Source::ALL.to_vec(),
                }
            }
        }
    }

    async fn read(&self, place: &Place) -> Result<Lying, NotRead> {
        let (folders, place) = (self.clone(), place.clone());
        let read = nessa_telemetry::blocking(move || {
            let path = places::path_of(&folders, &place).ok_or(NotRead::Gone)?;
            reading::lying(place.kind, &path)
        });
        read.await.map_err(|why| {
            tracing::warn!(%why, "an agent or a skill of another tool could not be read");
            NotRead::Unreadable
        })?
    }
}
