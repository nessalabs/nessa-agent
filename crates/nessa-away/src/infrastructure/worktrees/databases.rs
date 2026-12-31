use super::{git_failed, ignored_files, place_in, GitWorktrees};
use crate::{
    application::{FillsDatabases, FoundDatabase, FoundServer},
    domain::{AwayError, ServerCopy, WhyMissing},
};
use async_trait::async_trait;
use nessa_databases_core::BESIDE_SQLITE;
use nessa_databases_talk::Secret;
use std::{
    fs,
    path::{Path, PathBuf},
};

const BESIDE: &str = ".nessa-copying-";
const OF_NESSA: &str =
    "# Nessa makes copies of databases here, and clears this folder by itself.\n*\n";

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
                folder,
                lands,
                (&path, &secrets),
            )),
            path,
        }));
        let committed = self.committed_env_files(folder).await?;
        let shares = committed
            .into_iter()
            .filter(|path| ignored_files::names_a_server_here(project, folder, (path, &secrets)));
        found.extend(shares.map(|path| FoundDatabase {
            path,
            stays_away: Some(WhyMissing::Address),
        }));
        Ok(found)
    }

    async fn servers_named(
        &self,
        project: &Path,
        folder: &Path,
        lands: &Path,
    ) -> Result<Vec<FoundServer>, AwayError> {
        let secrets = self.secrets_missing(project, folder).await?;
        let put = |path: &&String| {
            ignored_files::is_env_file(path) && fs::symlink_metadata(folder.join(path)).is_ok()
        };
        let named = secrets.iter().filter(put).flat_map(|path| {
            ignored_files::servers_named(project, folder, lands, (path, &secrets))
        });
        Ok(named.collect())
    }

    fn address_of_server(&self, copy: &ServerCopy) -> Option<Secret> {
        ignored_files::address_of_server(copy)
    }

    async fn makes_room(&self, folder: &Path) -> Result<PathBuf, WhyMissing> {
        clears_old_rooms(folder);
        let mut room = tempfile::Builder::new();
        let room = room.prefix(BESIDE).tempdir_in(folder);
        let nobodys_work = |room: tempfile::TempDir| {
            fs::write(room.path().join(".gitignore"), OF_NESSA)?;
            Ok(room.keep())
        };
        room.and_then(nobodys_work).map_err(|error| {
            tracing::warn!(%error, "a worktree has no place to make copies in");
            WhyMissing::Failed
        })
    }

    async fn put_database(&self, made: &Path, folder: &Path, path: &str) -> Result<(), WhyMissing> {
        let is_there = |ending: &&str| fs::symlink_metadata(folder.join(format!("{path}{ending}")));
        let mut names = [""].iter().chain(&BESIDE_SQLITE);
        if names.any(|ending| is_there(ending).is_ok()) {
            return Err(WhyMissing::InUse);
        }
        let failed = |error: AwayError| {
            tracing::warn!(%error, path, "a database was copied and can't be put in its place");
            WhyMissing::Failed
        };
        let place = place_in(folder, path).map_err(failed)?;
        let made = tempfile::TempPath::try_from_path(made);
        let made = made.map_err(|error| failed(git_failed(error)))?;
        made.persist_noclobber(place)
            .map_err(|refused| match refused.error.kind() {
                std::io::ErrorKind::AlreadyExists => WhyMissing::InUse,
                _ => failed(git_failed(refused.error)),
            })
    }

    async fn clears_room(&self, room: &Path) -> Result<(), AwayError> {
        clears(room).map_err(git_failed)
    }
}

fn clears(room: &Path) -> std::io::Result<()> {
    for copy in fs::read_dir(room)? {
        let copy = copy?;
        if copy.file_name() != ".gitignore" {
            fs::remove_file(copy.path())?;
        }
    }
    fs::remove_dir_all(room)
}

fn clears_old_rooms(folder: &Path) {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let is_room = |one: &fs::DirEntry| {
        one.file_name().to_string_lossy().starts_with(BESIDE)
            && one.file_type().is_ok_and(|kind| kind.is_dir())
            && fs::read(one.path().join(".gitignore")).is_ok_and(|said| said == OF_NESSA.as_bytes())
    };
    for room in all.filter(is_room) {
        if let Err(error) = clears(&room.path()) {
            tracing::warn!(%error, "what an earlier copy left in a worktree is not cleared");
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
