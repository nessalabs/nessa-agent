#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod installs;
mod places;
mod reading;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use nessa_definitions::application::{Elsewhere, Lying, NotRead, Places};
use nessa_definitions::domain::{Place, Source};
use nessa_types::agents::AgentId;

const RECORD: &str = ".skill-lock.json";

pub type Process = BTreeMap<OsString, OsString>;

#[derive(Clone, Debug, Default)]
pub struct AgentFolders {
    folders: BTreeMap<Source, PathBuf>,
    record: Option<PathBuf>,
}

impl AgentFolders {
    pub fn new(folders: impl IntoIterator<Item = (Source, PathBuf)>) -> Self {
        let folders: BTreeMap<_, _> = folders.into_iter().collect();
        let shared = folders.iter().find(|(source, _)| source.tool().is_none());
        Self {
            record: shared.map(|(_, folder)| folder.join(RECORD)),
            folders,
        }
    }

    pub fn of(
        home: Option<PathBuf>,
        process: &Process,
        account: fn(AgentId, &Process) -> Option<PathBuf>,
    ) -> Self {
        let folder = |source: Source| match source.tool() {
            Some(tool) => account(AgentId::parse(tool.name())?, process),
            None => home.as_ref().map(|home| home.join(".agents")),
        };
        let folders = Self::new(Source::all().filter_map(|source| Some((source, folder(source)?))));
        let state = process.get(OsStr::new("XDG_STATE_HOME"));
        match state.filter(|state| !state.is_empty()) {
            None => folders,
            Some(state) => Self {
                record: Some(Path::new(state).join("skills").join(RECORD)),
                ..folders
            },
        }
    }

    pub fn folder(&self, source: Source) -> Option<&PathBuf> {
        self.folders.get(&source)
    }

    pub fn record(&self) -> Option<&PathBuf> {
        self.record.as_ref()
    }
}

#[async_trait]
impl Elsewhere for AgentFolders {
    async fn places(&self) -> Places {
        let folders = self.clone();
        let found = nessa_telemetry::blocking(move || places::all(&folders)).await;
        match found {
            Ok(found) => Places {
                found: found.places,
                origins: found.origins,
                unread: found.unread,
            },
            Err(why) => {
                tracing::warn!(%why, "the folders of other tools could not be read");
                Places {
                    unread: Source::all().collect(),
                    ..Places::default()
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
