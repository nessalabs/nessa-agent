use super::{git_failed, ignored_files, place_in, GitWorktrees};
use crate::{
    application::{FillsDatabases, FoundDatabase},
    domain::{AwayError, WhyMissing},
};
use async_trait::async_trait;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const BESIDE: &str = ".nessa-copying";

#[async_trait]
impl FillsDatabases for GitWorktrees {
    async fn databases_missing(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
        paths: &[String],
    ) -> Result<Vec<FoundDatabase>, AwayError> {
        let is_missing = |path: &String| fs::symlink_metadata(folder.join(path)).is_err();
        let is_elsewhere = |path: &String| is_in_another_repository(project, Path::new(path));
        let missing = paths.iter().filter(|path| is_missing(path)).cloned();
        let (others, missing): (Vec<_>, Vec<_>) = missing.partition(is_elsewhere);
        let ignored = self.ignored_there(folder, &missing).await?;
        let found = missing.into_iter().map(|path| FoundDatabase {
            stays_away: (!ignored.contains(&path)).then_some(WhyMissing::NotIgnored),
            path,
        });
        let mut found: Vec<_> = found.collect();

        let mut named = others;
        let mut left_out = Vec::new();
        let secrets = self.secrets_missing(project, folder).await?;
        for path in &secrets {
            if !ignored_files::is_env_file(path) {
                continue;
            }
            if is_missing(path) {
                left_out.push(path.clone());
                continue;
            }
            let names = ignored_files::databases_named(project, folder, lands, (path, &secrets));
            let is_new = |path: &String| is_missing(path) && !paths.contains(path);
            named.extend(names.into_iter().filter(is_new));
        }
        named.sort();
        named.dedup();
        found.extend(named.into_iter().map(|path| FoundDatabase {
            path,
            stays_away: Some(WhyMissing::NotLookedFor),
        }));
        found.extend(left_out.into_iter().map(|path| FoundDatabase {
            stays_away: Some(ignored_files::why_left_out(
                project,
                lands,
                (&path, &secrets),
            )),
            path,
        }));
        Ok(found)
    }

    async fn beside(&self, folder: &Path, at: usize) -> Result<PathBuf, WhyMissing> {
        let beside = folder.join(BESIDE);
        match fs::create_dir(&beside) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                tracing::warn!(%error, "a worktree has no place to make copies in");
                Err(WhyMissing::Failed)
            }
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

fn is_in_another_repository(project: &Path, path: &Path) -> bool {
    let mut folders = path.ancestors().skip(1);
    folders.any(|within| {
        !within.as_os_str().is_empty()
            && fs::symlink_metadata(project.join(within).join(".git")).is_ok()
    })
}
