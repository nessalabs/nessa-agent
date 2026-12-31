use std::collections::BTreeSet;
use std::fs::{self, DirEntry};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use nessa_definitions::domain::{Kind, Place, Source, SKILL_FILE};

use crate::AgentFolders;

const DEEPEST: usize = 4;

#[derive(Default)]
pub struct All {
    pub places: Vec<(Place, PathBuf)>,
    pub unread: Vec<Source>,
}

pub fn all(folders: &AgentFolders) -> All {
    let mut all = All::default();
    let mut seen = BTreeSet::new();
    for source in Source::ALL {
        let Some(folder) = folders.folder(source) else {
            continue;
        };
        let mut whole = true;
        for kind in [Kind::Agent, Kind::Skill] {
            let found = match (kind, source) {
                (Kind::Agent, Source::Claude) => agents(&folder.join("agents"), "md", DEEPEST),
                (Kind::Agent, Source::Codex) => agents(&folder.join("agents"), "toml", 1),
                (Kind::Agent, Source::Shared) => Ok(Vec::new()),
                (Kind::Skill, _) => skills(&folder.join("skills")),
            };
            let Ok(found) = found else {
                whole = false;
                continue;
            };
            for (path, at) in found {
                let place = Place { source, kind, path };
                let readable = Place::read(&place.written()).as_ref() == Some(&place);
                if readable && seen.insert((kind, fs::canonicalize(&at).unwrap_or(at.clone()))) {
                    all.places.push((place, at));
                }
            }
        }
        if !whole {
            tracing::warn!(
                source = source.as_str(),
                "a folder of agents or skills could not be read"
            );
            all.unread.push(source);
        }
    }
    all
}

pub fn path_of(folders: &AgentFolders, place: &Place) -> Option<PathBuf> {
    let found = all(folders).places.into_iter();
    found
        .into_iter()
        .find_map(|(one, at)| (one == *place).then_some(at))
}

pub fn shown(folder: &Path) -> io::Result<Vec<(String, DirEntry)>> {
    let entries = match fs::read_dir(folder) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut shown = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            if !name.starts_with('.') {
                shown.push((name.to_owned(), entry));
            }
        }
    }
    shown.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(shown)
}

fn agents(folder: &Path, ending: &str, deepest: usize) -> io::Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    for (name, entry) in shown(folder)? {
        let at = entry.path();
        if at.is_file() {
            if at.extension().is_some_and(|its| its == ending) {
                found.push((name, at));
            }
        } else if deepest > 1 && entry.file_type()?.is_dir() {
            let inner = agents(&at, ending, deepest - 1)?;
            found.extend(
                inner
                    .into_iter()
                    .map(|(rest, at)| (format!("{name}/{rest}"), at)),
            );
        }
    }
    Ok(found)
}

fn skills(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let found = shown(folder)?.into_iter();
    let found = found.map(|(name, entry)| (name, entry.path()));
    Ok(found
        .filter(|(_, at)| at.join(SKILL_FILE).is_file())
        .collect())
}
