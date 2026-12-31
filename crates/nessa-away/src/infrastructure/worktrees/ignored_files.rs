use super::{place_in, words, GitWorktrees};
use crate::domain::AwayError;
use nessa_databases_core::{
    database_it_is_beside, is_env, is_named_as_sqlite, learn, with_files_elsewhere, Known,
    BESIDE_SQLITE, SQLITE_START,
};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs::{self, File, OpenOptions, Permissions},
    io::{ErrorKind, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

const OWNER_ONLY: u32 = 0o600;

impl GitWorktrees {
    pub(super) async fn what_counts(&self, folder: &Path) -> Result<Vec<OsString>, AwayError> {
        let mut listed = words(["ls-files", "--others", "--exclude-standard", "--full-name"]);
        listed.extend(words(["-z", "--"]));
        let ending = |ending| format!(":(top,glob)**/*{ending}").into();
        listed.extend(BESIDE_SQLITE.map(ending));
        let there = self.run(folder, None, listed).await?;
        let databases: Vec<_> = there
            .split('\0')
            .filter_map(|path| Some((path, database_it_is_beside(path)?.to_owned())))
            .collect();
        let mut counts = words([":/"]);
        if databases.is_empty() {
            return Ok(counts);
        }
        let paths: Vec<_> = databases.iter().map(|(_, path)| path.clone()).collect();
        let ignored = self.ignored(folder, &paths, &[]).await?;
        let of_ignored = databases.iter().filter(|(_, path)| ignored.contains(path));
        counts.extend(of_ignored.map(|(path, _)| format!(":(top,exclude,literal){path}").into()));
        Ok(counts)
    }

    pub(super) async fn open_changes(&self, folder: &Path) -> Result<String, AwayError> {
        let mut open = words(["status", "--porcelain", "--ignore-submodules=none", "--"]);
        open.extend(self.what_counts(folder).await?);
        self.run(folder, None, open).await
    }

    pub(super) async fn adds_all(
        &self,
        folder: &Path,
        index: Option<&Path>,
    ) -> Result<(), AwayError> {
        let mut adds = words(["add", "--all", "--"]);
        adds.extend(self.what_counts(folder).await?);
        self.run(folder, index, adds).await.map(|_| ())
    }
}

pub(super) fn is_env_file(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(is_env)
}

pub(super) fn put_secret(
    project: &Path,
    folder: &Path,
    lands: &Path,
    path: &str,
) -> Result<(), AwayError> {
    let from = project.join(path);
    let place = place_in(folder, path)?;
    let put = match is_env_file(path) {
        true => put_env(&from, &place, project, lands),
        false => fs::copy(&from, &place).map(|_| ()),
    };
    match put {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(AwayError::Files(format!("{path}: {error}")))
        }
        _ => Ok(()),
    }
}

fn put_env(from: &Path, place: &Path, project: &Path, lands: &Path) -> std::io::Result<()> {
    let text = fs::read(from)?;
    let rights = fs::metadata(from)?.permissions().mode();
    let Some(text) = naming_own_places(text, from, project, lands) else {
        tracing::warn!(file = %from.display(), "a file's addresses can't name the worktree");
        return Ok(());
    };
    let mut new = OpenOptions::new();
    let new = new.write(true).create_new(true).mode(OWNER_ONLY);
    let mut new = new.open(place)?;
    let written = new
        .write_all(&text)
        .and_then(|()| new.set_permissions(Permissions::from_mode(rights)));
    written.inspect_err(|_| {
        let _ = fs::remove_file(place);
    })
}

fn naming_own_places(text: Vec<u8>, from: &Path, project: &Path, lands: &Path) -> Option<Vec<u8>> {
    let projects = names_of(project);
    let own = |path: &str| {
        let path = Path::new(path);
        let within = within(path, &projects)?;
        if path.starts_with(lands) || !is_sqlite(path) {
            return None;
        }
        lands.join(within).to_str().map(str::to_owned)
    };
    let read = String::from_utf8_lossy(&text);
    let now = with_files_elsewhere(&read, known_beside(from), own)?;
    let is_as_it_was = now == read;
    let is_text = matches!(read, std::borrow::Cow::Borrowed(_));
    match (is_as_it_was, is_text) {
        (true, _) => Some(text),
        (false, true) => Some(now.into_bytes()),
        (false, false) => None,
    }
}

pub(super) fn databases_named(
    project: &Path,
    folder: &Path,
    lands: &Path,
    path: &str,
) -> Vec<String> {
    let Ok(text) = fs::read(folder.join(path)) else {
        return Vec::new();
    };
    let named = RefCell::new(Vec::new());
    let own = [lands.to_owned()];
    let _ = with_files_elsewhere(
        &String::from_utf8_lossy(&text),
        known_beside(&project.join(path)),
        |path| {
            let within = within(Path::new(path), &own)?;
            let theirs = project.join(&within);
            if theirs.is_file() && is_sqlite(&theirs) {
                named
                    .borrow_mut()
                    .extend(within.to_str().map(str::to_owned));
            }
            None
        },
    );
    named.into_inner()
}

fn known_beside(env: &Path) -> Known {
    let home = std::env::home_dir();
    let home = home.as_deref().and_then(Path::to_str);
    let home = home.map(|home| ("HOME".to_owned(), home.trim_end_matches('/').to_owned()));
    let mut known: Known = home.into_iter().collect();
    let beside = env.parent().and_then(|folder| fs::read_dir(folder).ok());
    let mut beside: Vec<_> = beside
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(is_env))
        .map(|entry| entry.path())
        .collect();
    beside.sort();
    for path in beside {
        if let Ok(text) = fs::read(path) {
            learn(&String::from_utf8_lossy(&text), &mut known);
        }
    }
    known
}

fn within(path: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    let is_plain = |part: Component<'_>| matches!(part, Component::Normal(_));
    names_of(path).into_iter().find_map(|path| {
        folders.iter().find_map(|folder| {
            let within = path.strip_prefix(folder).ok()?;
            let is_inside = within.components().next().is_some();
            (is_inside && within.components().all(is_plain)).then(|| within.to_owned())
        })
    })
}

fn names_of(path: &Path) -> Vec<PathBuf> {
    let by_its_folder = || {
        let folder = fs::canonicalize(path.parent()?).ok()?;
        Some(folder.join(path.file_name()?))
    };
    let names = [
        Some(path.to_owned()),
        by_its_folder(),
        fs::canonicalize(path).ok(),
    ];
    names.into_iter().flatten().collect()
}

fn is_sqlite(path: &Path) -> bool {
    let starts_right = || {
        let mut start = [0; SQLITE_START.len()];
        File::open(path)
            .is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *SQLITE_START)
    };
    let is_one_word = |name: &str| !name.contains(char::is_whitespace);
    let name = path.file_name().and_then(|name| name.to_str());
    match path.is_file() {
        true => name.is_some_and(is_named_as_sqlite) || starts_right(),
        false => name.is_some_and(|name| is_named_as_sqlite(name) && is_one_word(name)),
    }
}
