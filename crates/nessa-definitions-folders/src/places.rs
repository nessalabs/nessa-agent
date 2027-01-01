use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirEntry};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use nessa_definitions::domain::{AgentFiles, Kind, Origin, Place, Source, SKILL_FILE};

use crate::installs::{self, Origins};
use crate::AgentFolders;

const DEEPEST: usize = 4;
const OTHERS_KEEP: [&str; 2] = [".git", ".DS_Store"];

#[derive(Default)]
pub struct All {
    pub places: Vec<Place>,
    pub origins: BTreeMap<Place, Origin>,
    pub unread: Vec<Source>,
}

struct Lies {
    places: Vec<(String, PathBuf)>,
    whole: bool,
}

pub struct Shown {
    pub entries: Vec<(String, DirEntry)>,
    pub hidden: usize,
    pub unnamed: usize,
}

pub fn all(folders: &AgentFolders) -> All {
    let mut all = All::default();
    let mut seen = BTreeSet::new();
    let installed = Installed::of(folders);
    for source in Source::all() {
        let mut whole = true;
        for kind in [Kind::Agent, Kind::Skill] {
            let found = one_kind(folders, source, kind);
            whole &= found.whole;
            for (path, at) in found.places {
                let place = Place { source, kind, path };
                if Place::read(&place.written()).as_ref() != Some(&place) {
                    whole = false;
                    continue;
                }
                let real = fs::canonicalize(&at).unwrap_or(at);
                let origin = installed.as_ref().and_then(|its| its.origin(kind, &real));
                if seen.insert((kind, real)) {
                    all.origins
                        .extend(origin.map(|origin| (place.clone(), origin)));
                    all.places.push(place);
                }
            }
        }
        if !whole {
            tracing::warn!(
                source = source.as_str(),
                "a folder of agents or skills could not be read in full"
            );
            all.unread.push(source);
        }
    }
    all
}

struct Installed {
    folder: PathBuf,
    origins: Origins,
}

impl Installed {
    fn of(folders: &AgentFolders) -> Option<Self> {
        let shared = Source::all().find(|source| source.tool().is_none())?;
        let folder = folders.folder(shared)?.join("skills");
        Some(Self {
            folder: fs::canonicalize(folder).ok()?,
            origins: installs::origins(folders.record()?),
        })
    }

    fn origin(&self, kind: Kind, real: &Path) -> Option<Origin> {
        let is_installed = kind == Kind::Skill && real.parent() == Some(&self.folder);
        let name = real.file_name().filter(|_| is_installed)?;
        self.origins.of(name.to_str()?).cloned()
    }
}

pub fn path_of(folders: &AgentFolders, place: &Place) -> Option<PathBuf> {
    let mut found = one_kind(folders, place.source, place.kind)
        .places
        .into_iter();
    found.find_map(|(path, at)| (path == place.path).then_some(at))
}

fn one_kind(folders: &AgentFolders, source: Source, kind: Kind) -> Lies {
    let mut lies = Lies {
        places: Vec::new(),
        whole: true,
    };
    let Some(folder) = folders.folder(source) else {
        return lies;
    };
    let read = match (kind, source.tool()) {
        (Kind::Agent, Some(tool)) => {
            let files = tool.agents();
            agents(&folder.join("agents"), "", files, DEEPEST, &mut lies)
        }
        (Kind::Agent, None) => Ok(()),
        (Kind::Skill, _) => skills(&folder.join("skills"), &mut lies),
    };
    lies.whole &= read.is_ok();
    lies
}

pub fn shown(folder: &Path) -> io::Result<Shown> {
    let mut shown = Shown {
        entries: Vec::new(),
        hidden: 0,
        unnamed: 0,
    };
    let entries = match fs::read_dir(folder) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(shown),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        match entry.file_name().to_str() {
            None => shown.unnamed += 1,
            Some(name) if OTHERS_KEEP.contains(&name) => {}
            Some(name) if name.starts_with('.') => shown.hidden += 1,
            Some(name) => shown.entries.push((name.to_owned(), entry)),
        }
    }
    shown.entries.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(shown)
}

fn agents(
    folder: &Path,
    under: &str,
    files: AgentFiles,
    deepest: usize,
    lies: &mut Lies,
) -> io::Result<()> {
    let shown = shown(folder)?;
    lies.whole &= shown.unnamed == 0;
    for (name, entry) in shown.entries {
        let at = entry.path();
        if at.is_dir() && files.in_subfolders {
            let deeper = deepest > 1
                && agents(&at, &format!("{under}{name}/"), files, deepest - 1, lies).is_ok();
            lies.whole &= deeper;
        } else if at.is_file() && at.extension().is_some_and(|its| its == files.ending) {
            lies.places.push((format!("{under}{name}"), at));
        }
    }
    Ok(())
}

fn skills(folder: &Path, lies: &mut Lies) -> io::Result<()> {
    let shown = shown(folder)?;
    lies.whole &= shown.unnamed == 0;
    for (name, entry) in shown.entries {
        let at = entry.path();
        match fs::metadata(at.join(SKILL_FILE)) {
            Ok(about) if about.is_file() => lies.places.push((name, at)),
            Err(why) if why.kind() == ErrorKind::PermissionDenied => lies.whole = false,
            _ => {}
        }
    }
    Ok(())
}
