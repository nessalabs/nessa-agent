#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod places;
mod reading;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use async_trait::async_trait;
use nessa_definitions::application::{Elsewhere, Lying, NotRead, Places};
use nessa_definitions::domain::{Place, Source};
use nessa_types::agents::AgentId;

pub type Process = BTreeMap<OsString, OsString>;

#[derive(Clone, Debug, Default)]
pub struct AgentFolders(BTreeMap<Source, PathBuf>);

impl AgentFolders {
    pub fn new(folders: impl IntoIterator<Item = (Source, PathBuf)>) -> Self {
        Self(folders.into_iter().collect())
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
        Self::new(Source::all().filter_map(|source| Some((source, folder(source)?))))
    }

    pub fn folder(&self, source: Source) -> Option<&PathBuf> {
        self.0.get(&source)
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
                unread: found.unread,
            },
            Err(why) => {
                tracing::warn!(%why, "the folders of other tools could not be read");
                Places {
                    found: Vec::new(),
                    unread: Source::all().collect(),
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
