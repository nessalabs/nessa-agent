use crate::part::{on_the_wire, ROOM_FOR_THE_REST};
use crate::{Database, Engine, Found, MAX_ANSWER_BYTES, MOST_DATABASES};
use nessa_databases_core::{addresses, is_env, is_named_as_sqlite, Address, Known, SQLITE_START};
use nessa_databases_talk::{is_a_name, MAX_SOURCE_CHARS};
use nessa_folder_reader::{files, is_among_nessas_own, text};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const DEEP: usize = 3;
const AROUND_A_DATABASE: usize = 90;
const MOST_ENV_BYTES: u64 = 64 * 1024;

pub(crate) enum Source {
    Postgres(Address),
    Sqlite(PathBuf),
}

pub(crate) fn find(folder: &Path) -> Found {
    let (paths, was_all) = files(folder, DEEP, |name| {
        is_env(name) || is_named_as_sqlite(name)
    });
    let mut found: Vec<Database> = Vec::new();
    for path in paths {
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
    let has_more = kept < all || !was_all;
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
    if path.matches('/').count() > DEEP {
        return None;
    }
    if is_env(path.rsplit('/').next()?) {
        if is_among_nessas_own(folder, path) {
            return None;
        }
        let (_, address) = env_file(folder, path)
            .into_iter()
            .find(|(name, _)| Some(name.as_str()) == variable)?;
        return Some((of_address(source, &address), Source::Postgres(address)));
    }
    let file = inside(folder, source)?;
    is_sqlite(folder, source).then(|| (of_file(source), Source::Sqlite(file)))
}

pub(crate) fn file_inside(folder: &Path, source: &str) -> Option<PathBuf> {
    let name = source.rsplit('/').next()?;
    inside(&folder.canonicalize().ok()?, source).filter(|_| is_named_as_sqlite(name))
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
        name: address.name.clone(),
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

fn env_file(folder: &Path, path: &str) -> BTreeMap<String, Address> {
    let Some(read) = text(folder, path, MOST_ENV_BYTES) else {
        return BTreeMap::new();
    };
    let within = path.rfind('/').map_or("", |at| &path[..=at]);
    let beside = fs::read_dir(folder.join(within)).into_iter().flatten();
    let names = beside.flatten().map(|one| one.file_name());
    let names = names.filter_map(|name| name.into_string().ok());
    let mut names: Vec<_> = names.filter(|name| is_env(name)).collect();
    names.sort();
    let texts = names
        .iter()
        .filter_map(|name| text(folder, &format!("{within}{name}"), MOST_ENV_BYTES));
    let mut known = Known::default().with_servers();
    known.learn(&texts.collect::<Vec<_>>());
    addresses(&read, &known)
}

fn is_sqlite(folder: &Path, path: &str) -> bool {
    let starts_right = |file: PathBuf| {
        let mut start = [0; 16];
        File::open(file)
            .is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *SQLITE_START)
    };
    is_named_as_sqlite(path) && inside(folder, path).is_some_and(starts_right)
}

fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let parts: Vec<_> = Path::new(path).components().collect();
    let is_plain = |part: &Component<'_>| matches!(part, Component::Normal(_));
    if parts.is_empty() || parts.len() > DEEP + 1 || !parts.iter().all(is_plain) {
        return None;
    }
    if is_among_nessas_own(folder, path) {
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
