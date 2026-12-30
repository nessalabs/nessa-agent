use crate::part::{on_the_wire, ROOM_FOR_THE_REST};
use crate::{Database, Engine, Found, MAX_ANSWER_BYTES, MOST_DATABASES};
use nessa_databases_core::{addresses, Address};
use nessa_databases_talk::{is_a_name, MAX_SOURCE_CHARS};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MOST_NAMES: usize = 20_000;
const AROUND_A_DATABASE: usize = 90;
const MOST_ENV_BYTES: u64 = 64 * 1024;
const SQLITE_START: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_ENDINGS: [&str; 4] = ["db", "sqlite", "sqlite3", "db3"];
const EXAMPLES: [&str; 4] = ["example", "sample", "template", "dist"];
const PASSED_OVER: [&str; 5] = ["node_modules", "target", "vendor", "dist", "build"];

pub(crate) enum Source {
    Postgres(Address),
    Sqlite(PathBuf),
}

pub(crate) fn find(folder: &Path) -> Found {
    let mut left = Some(MOST_NAMES);
    let top = names(folder, &mut left);
    let mut places: Vec<(String, bool)> = Vec::new();
    let mut below: Vec<(String, bool)> = Vec::new();
    for (name, is_folder) in top {
        if !is_folder {
            places.push((name, false));
        } else if !name.starts_with('.') && !PASSED_OVER.contains(&name.as_str()) {
            for (inner, _) in names(&folder.join(&name), &mut left)
                .into_iter()
                .filter(|(_, is_folder)| !is_folder)
            {
                below.push((format!("{name}/{inner}"), false));
            }
        }
    }
    let mut found: Vec<Database> = Vec::new();
    for (path, _) in places.into_iter().chain(below) {
        let name = path.rsplit('/').next().unwrap_or(&path);
        if is_env(name) {
            for (variable, address) in env_file(folder, &path) {
                let one = of_address(&format!("{path}#{variable}"), &address);
                let is_known = |other: &Database| {
                    Database {
                        source: one.source.clone(),
                        ..other.clone()
                    } == one
                };
                if !found.iter().any(is_known) {
                    found.push(one);
                }
            }
        } else if is_sqlite(folder, &path) {
            found.push(of_file(&path));
        }
        if found.len() > MOST_DATABASES {
            break;
        }
    }
    let all = found.len();
    found.retain(fits);
    let mut room = MAX_ANSWER_BYTES - ROOM_FOR_THE_REST;
    let kept = found
        .iter()
        .take(MOST_DATABASES)
        .take_while(|one| {
            let words = [Some(&one.source), Some(&one.name), one.host.as_ref()];
            let words = words.into_iter().flatten().map(|word| on_the_wire(word));
            let size = AROUND_A_DATABASE + words.sum::<usize>();
            let fits = size <= room;
            room = room.saturating_sub(size);
            fits
        })
        .count();
    found.truncate(kept);
    let has_more = kept < all || left.is_none();
    Found {
        databases: found,
        has_more,
    }
}

pub(crate) fn open(folder: &Path, source: &str) -> Option<(Database, Source)> {
    let (path, variable) = match source.rsplit_once('#') {
        Some((path, variable)) => (path, Some(variable)),
        None => (source, None),
    };
    if is_env(path.rsplit('/').next()?) {
        let (_, address) = env_file(folder, path)
            .into_iter()
            .find(|(name, _)| Some(name.as_str()) == variable)?;
        return Some((of_address(source, &address), Source::Postgres(address)));
    }
    let file = inside(folder, source)?;
    is_sqlite(folder, source).then(|| (of_file(source), Source::Sqlite(file)))
}

fn fits(one: &Database) -> bool {
    one.source.chars().nth(MAX_SOURCE_CHARS).is_none()
        && is_a_name(&one.name)
        && one.host.as_deref().is_none_or(is_a_name)
}

fn of_address(source: &str, address: &Address) -> Database {
    Database {
        source: source.into(),
        engine: Engine::Postgres,
        name: address.name.clone().unwrap_or_else(|| address.place.host()),
        host: Some(address.place.host()),
        port: Some(address.port),
        is_here: address.place.is_here(),
    }
}

fn of_file(path: &str) -> Database {
    Database {
        source: path.into(),
        engine: Engine::Sqlite,
        name: path.rsplit('/').next().unwrap_or(path).into(),
        host: None,
        port: None,
        is_here: true,
    }
}

fn names(folder: &Path, left: &mut Option<usize>) -> Vec<(String, bool)> {
    let Some(most) = *left else {
        return Vec::new();
    };
    let mut seen = 0;
    let mut names: Vec<(String, bool)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .take(most + 1)
        .inspect(|_| seen += 1)
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().into_string().ok()?;
            (kind.is_file() || kind.is_dir()).then_some((name, kind.is_dir()))
        })
        .collect();
    *left = most.checked_sub(seen);
    names.sort();
    names
}

fn is_env(name: &str) -> bool {
    name == ".env"
        || name
            .strip_prefix(".env.")
            .is_some_and(|rest| !rest.split('.').any(|part| EXAMPLES.contains(&part)))
}

fn env_file(folder: &Path, path: &str) -> Vec<(String, Address)> {
    let text = inside(folder, path)
        .filter(|file| fs::metadata(file).is_ok_and(|facts| facts.len() <= MOST_ENV_BYTES))
        .and_then(|file| fs::read_to_string(file).ok());
    text.map(|text| addresses(&text)).unwrap_or_default()
}

fn is_sqlite(folder: &Path, path: &str) -> bool {
    let has_ending = path
        .rsplit_once('.')
        .is_some_and(|(_, ending)| SQLITE_ENDINGS.contains(&ending));
    let starts_right = |file: PathBuf| {
        let mut start = [0; 16];
        File::open(file)
            .is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *SQLITE_START)
    };
    has_ending && inside(folder, path).is_some_and(starts_right)
}

fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let parts: Vec<_> = Path::new(path).components().collect();
    let is_plain = |part: &Component<'_>| matches!(part, Component::Normal(_));
    if parts.is_empty() || parts.len() > 2 || !parts.iter().all(is_plain) {
        return None;
    }
    let mut at = folder.to_path_buf();
    for part in parts {
        at.push(part);
        if fs::symlink_metadata(&at).ok()?.is_symlink() {
            return None;
        }
    }
    at.is_file().then_some(at)
}
