//! `launch-sources.json`: the stored launch source of every agent, written
//! through a private temporary file renamed into place.
//!
//! ```text
//! open(seed from config.json when no file) ──▶ selection() ──▶ provider build, agents.list
//! set(agent, choice) ──▶ file replaced ──▶ changes() wakes agents.list readers
//! ```

use crate::agents::application::{LaunchSourceChoice, LaunchSourceSelection};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_types::agents::AgentId;
use serde_json::{Map, Value};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const FILE: &str = "launch-sources.json";
const MAX_BYTES: u64 = 4096;

/// Why a launch source could not be stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourceError {
    /// The agent has no mock.
    NotOffered,
    /// The file could not be written; the stored choice is as it was.
    Storage,
}

/// The stored launch sources, and a wake for each change.
pub struct LaunchSourcePreferences {
    directory: PathBuf,
    selection: Mutex<LaunchSourceSelection>,
    changes: tokio::sync::watch::Sender<u64>,
}

impl LaunchSourcePreferences {
    /// Load `launch-sources.json` under `directory`. When there is no file,
    /// `seed` (the agents config.json marks `"mock": true`) is the stored
    /// choice, written once so the file is from then on the only authority.
    pub fn open(directory: PathBuf, seed: &[AgentId]) -> Result<Arc<Self>, LaunchSourceError> {
        create_directory(&directory).map_err(|_| LaunchSourceError::Storage)?;
        let selection = match read(&directory.join(FILE)) {
            Some(stored) => stored,
            None => {
                let seeded =
                    seed.iter()
                        .fold(LaunchSourceSelection::default(), |selection, agent| {
                            selection
                                .with(*agent, LaunchSourceChoice::Mock)
                                .unwrap_or(selection)
                        });
                if seeded != LaunchSourceSelection::default() {
                    write(&directory, &seeded)?;
                }
                seeded
            }
        };
        Ok(Arc::new(Self {
            directory,
            selection: Mutex::new(selection),
            changes: tokio::sync::watch::Sender::new(0),
        }))
    }

    /// The choice stored now.
    pub fn selection(&self) -> LaunchSourceSelection {
        self.selection
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Store `choice` for `agent`. Answers whether the stored choice changed.
    pub fn set(
        &self,
        agent: AgentId,
        choice: LaunchSourceChoice,
    ) -> Result<bool, LaunchSourceError> {
        let mut current = self.selection.lock().unwrap_or_else(|p| p.into_inner());
        let next = current
            .with(agent, choice)
            .ok_or(LaunchSourceError::NotOffered)?;
        if next == *current {
            return Ok(false);
        }
        write(&self.directory, &next)?;
        *current = next;
        drop(current);
        self.changes.send_modify(|count| *count += 1);
        Ok(true)
    }

    /// Wakes after each stored change.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

/// The stored selection, or none when there is no file. A file that cannot
/// be read or parsed runs every agent on its own program: the mock is a
/// developer's choice, and its absence never stops the gateway.
fn read(path: &Path) -> Option<LaunchSourceSelection> {
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "launch sources could not be opened; every agent runs its own program");
            return Some(LaunchSourceSelection::default());
        }
    };
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_BYTES {
        tracing::warn!(path = %path.display(), "launch sources could not be read; every agent runs its own program");
        return Some(LaunchSourceSelection::default());
    }
    Some(parse(&bytes))
}

fn parse(bytes: &[u8]) -> LaunchSourceSelection {
    let Ok(Value::Object(members)) = serde_json::from_slice::<Value>(bytes) else {
        return LaunchSourceSelection::default();
    };
    members
        .iter()
        .filter_map(|(name, value)| {
            Some((
                AgentId::parse(name)?,
                LaunchSourceChoice::named(value.as_str()?)?,
            ))
        })
        .fold(
            LaunchSourceSelection::default(),
            |selection, (agent, choice)| selection.with(agent, choice).unwrap_or(selection),
        )
}

fn write(directory: &Path, selection: &LaunchSourceSelection) -> Result<(), LaunchSourceError> {
    let document: Map<String, Value> = selection
        .choices()
        .map(|(agent, choice)| (agent.name().to_owned(), Value::from(choice.name())))
        .collect();
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| LaunchSourceError::Storage)?;
    serde_json::to_writer(file.as_file_mut(), &document).map_err(|_| LaunchSourceError::Storage)?;
    file.as_file_mut()
        .write_all(b"\n")
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| LaunchSourceError::Storage)?;
    file.persist(&directory.join(FILE))
        .map_err(|_| LaunchSourceError::Storage)?;
    sync_directory(directory).map_err(|_| LaunchSourceError::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> tempfile::TempDir {
        tempfile::tempdir().expect("temporary directory")
    }

    #[test]
    fn config_seeds_the_stored_choice_once_and_the_file_wins_after() {
        let directory = private();
        let path = directory.path().join("agents");
        let first = LaunchSourcePreferences::open(path.clone(), &[AgentId::CLAUDE]).expect("open");
        assert_eq!(
            first.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
        first
            .set(AgentId::CLAUDE, LaunchSourceChoice::Default)
            .expect("set");
        let again = LaunchSourcePreferences::open(path, &[AgentId::CLAUDE]).expect("reopen");
        assert_eq!(
            again.selection().get(AgentId::CLAUDE),
            LaunchSourceChoice::Default
        );
    }

    #[test]
    fn a_set_is_stored_wakes_readers_and_a_repeat_changes_nothing() {
        let directory = private();
        let path = directory.path().join("agents");
        let preferences = LaunchSourcePreferences::open(path.clone(), &[]).expect("open");
        let mut changes = preferences.changes();
        assert_eq!(
            preferences.set(AgentId::CODEX, LaunchSourceChoice::Mock),
            Ok(true)
        );
        assert!(changes.has_changed().expect("sender alive"));
        changes.mark_unchanged();
        assert_eq!(
            preferences.set(AgentId::CODEX, LaunchSourceChoice::Mock),
            Ok(false)
        );
        assert!(!changes.has_changed().expect("sender alive"));
        let reopened = LaunchSourcePreferences::open(path, &[]).expect("reopen");
        assert_eq!(
            reopened.selection().get(AgentId::CODEX),
            LaunchSourceChoice::Mock
        );
    }

    #[test]
    fn an_unreadable_or_foreign_file_runs_every_agent_on_its_own_program() {
        for document in [
            &b"not json"[..],
            b"[]",
            br#"{"claude":true}"#,
            br#"{"claude":"installed"}"#,
        ] {
            assert_eq!(parse(document), LaunchSourceSelection::default());
        }
        assert_eq!(
            parse(br#"{"claude":"mock","nobody":"mock"}"#).get(AgentId::CLAUDE),
            LaunchSourceChoice::Mock
        );
    }

    #[test]
    fn an_agent_with_no_mock_is_refused() {
        let directory = private();
        let preferences =
            LaunchSourcePreferences::open(directory.path().join("agents"), &[]).expect("open");
        let without_mock = AgentId::ALL
            .iter()
            .copied()
            .find(|agent| agent.descriptor().mock_command.is_none());
        if let Some(agent) = without_mock {
            assert_eq!(
                preferences.set(agent, LaunchSourceChoice::Mock),
                Err(LaunchSourceError::NotOffered)
            );
        }
    }
}
