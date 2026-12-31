use super::{git_failed, place_in, put_beside, GitWorktrees};
use crate::{
    application::{FillsDatabases, FoundDatabase},
    domain::{AwayError, WhyMissing},
};
use async_trait::async_trait;
use nessa_databases_core::{is_named_as_sqlite, with_files_elsewhere, SQLITE_START};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Component, Path, PathBuf},
};

const BESIDE: &str = ".nessa-copying";

#[async_trait]
impl FillsDatabases for GitWorktrees {
    async fn databases_missing(
        &self,
        folder: &Path,
        paths: &[String],
    ) -> Result<Vec<FoundDatabase>, AwayError> {
        let is_missing = |path: &&String| fs::symlink_metadata(folder.join(path)).is_err();
        let missing: Vec<_> = paths.iter().filter(is_missing).cloned().collect();
        let ignored = self.ignored_there(folder, &missing).await?;
        let found = missing.into_iter().map(|path| FoundDatabase {
            is_ignored: ignored.contains(&path),
            path,
        });
        Ok(found.collect())
    }

    async fn beside(&self, folder: &Path, at: usize) -> Result<PathBuf, AwayError> {
        let beside = folder.join(BESIDE);
        match fs::create_dir(&beside) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(git_failed(error)),
            _ => Ok(beside.join(at.to_string())),
        }
    }

    async fn put_database(&self, made: &Path, folder: &Path, path: &str) -> Result<(), WhyMissing> {
        let put =
            place_in(folder, path).and_then(|place| fs::rename(made, place).map_err(git_failed));
        put.map_err(|error| {
            tracing::warn!(%error, path, "a database was copied and can't be put in its place");
            WhyMissing::Failed
        })
    }

    async fn clear_beside(&self, folder: &Path) -> Result<(), AwayError> {
        match fs::remove_dir_all(folder.join(BESIDE)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(git_failed(error)),
            _ => Ok(()),
        }
    }
}

fn names_own_places(text: &str, home: Option<&str>, project: &Path, folder: &Path) -> String {
    let projects = [Some(project.to_owned()), fs::canonicalize(project).ok()];
    with_files_elsewhere(text, home, |path| {
        let path = Path::new(path);
        let is_plain = |part: Component<'_>| matches!(part, Component::Normal(_));
        let within = names_of(path).find_map(|path| {
            let mut projects = projects.iter().flatten();
            projects.find_map(|project| {
                let within = path.strip_prefix(project).ok()?;
                within.components().all(is_plain).then(|| within.to_owned())
            })
        })?;
        let place = is_sqlite(path).then(|| folder.join(within))?;
        place.to_str().map(str::to_owned)
    })
}

fn names_of(path: &Path) -> impl Iterator<Item = PathBuf> {
    let by_its_folder = || {
        let folder = fs::canonicalize(path.parent()?).ok()?;
        Some(folder.join(path.file_name()?))
    };
    let names = [
        Some(path.to_owned()),
        by_its_folder(),
        fs::canonicalize(path).ok(),
    ];
    names.into_iter().flatten()
}

fn is_sqlite(path: &Path) -> bool {
    let starts_right = || {
        let mut start = [0; SQLITE_START.len()];
        path.is_file()
            && File::open(path)
                .is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *SQLITE_START)
    };
    path.to_str().is_some_and(is_named_as_sqlite) || starts_right()
}

pub(super) fn put_env_beside(project: &Path, folder: &Path, path: &str) -> Result<(), AwayError> {
    let Some(place) = put_beside(project, folder, path)? else {
        return Ok(());
    };
    let Ok(text) = fs::read_to_string(&place) else {
        return Ok(());
    };
    let home = std::env::home_dir();
    let home = home.as_deref().and_then(Path::to_str);
    let named = names_own_places(&text, home, project, folder);
    if named == text {
        return Ok(());
    }
    fs::write(&place, named).map_err(|error| {
        let _ = fs::remove_file(&place);
        AwayError::Files(format!("{path}: {error}"))
    })
}
