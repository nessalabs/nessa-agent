use crate::reader::{empty_tree, inside, named, trimmed, Git};
use crate::room::Room;
use nessa_changes::application::{Look, RepositoryRoot, SourceError};
use nessa_changes::domain::{blob_id, ObjectId, RepoPath, MAX_KEPT_FILE_BYTES};
use std::collections::BTreeSet;
#[cfg(unix)]
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io::{Seek, Write};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::UNIX_EPOCH;

pub(crate) const KEPT_INDEX: &str = "nessa-turns-index";
pub(crate) const INDEX_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;
pub(crate) const LOCK_AGE_MS: u64 = 24 * 60 * 60 * 1000;

pub(crate) fn went_wrong(error: std::io::Error) -> SourceError {
    SourceError::GitFailed(error.to_string())
}

pub(crate) fn index_name(at: u64) -> String {
    format!("{KEPT_INDEX}-{}", at / INDEX_AGE_MS)
}

fn lock_name(at: u64) -> String {
    format!("{KEPT_INDEX}-{at}-")
}

fn is_abandoned(lock: &str, at: u64) -> bool {
    let made = lock.strip_prefix(KEPT_INDEX).and_then(|rest| {
        let (made, _) = rest.strip_prefix('-')?.split_once('-')?;
        made.parse::<u64>().ok()
    });
    made.is_none_or(|made| made + LOCK_AGE_MS < at)
}

fn remove_old_indexes(folder: &Path, kept: &Path, at: u64) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(KEPT_INDEX) || entry.path() == kept {
            continue;
        }
        if !name.ends_with(".lock") || is_abandoned(&name, at) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn copied(kept: &Path, scratch: &Path) -> std::io::Result<()> {
    std::fs::copy(kept, scratch)?;
    let written = std::fs::metadata(kept)?.modified()?;
    let copy = File::options().write(true).open(scratch)?;
    copy.set_modified(written)
}

pub(crate) fn listed(paths: &BTreeSet<RepoPath>) -> Result<File, SourceError> {
    let mut list = tempfile::tempfile().map_err(went_wrong)?;
    for path in paths {
        list.write_all(path.as_str().as_bytes())
            .and_then(|()| list.write_all(&[0]))
            .map_err(went_wrong)?;
    }
    list.rewind().map_err(went_wrong)?;
    Ok(list)
}

pub(crate) fn names_of(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    output
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
}

fn folders_of(output: &[u8]) -> impl Iterator<Item = &[u8]> {
    let names = output.split(|byte| *byte == 0);
    names.filter_map(|name| name.strip_suffix(b"/"))
}

fn without_slash(name: &[u8]) -> &[u8] {
    name.strip_suffix(b"/").unwrap_or(name)
}

fn stamp(metadata: &Metadata) -> String {
    let changed = metadata.modified().ok();
    let changed = changed.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    format!(
        "{} {changed:?} {:?}",
        metadata.len(),
        metadata.permissions()
    )
}

fn unnamed(repository: &RepositoryRoot, name: &[u8]) -> String {
    #[cfg(unix)]
    let at = repository.root.join(OsStr::from_bytes(name));
    #[cfg(not(unix))]
    let at = repository.root.join(&*String::from_utf8_lossy(name));
    let seen = std::fs::symlink_metadata(at).map(|found| stamp(&found));
    format!("{name:?} {}\0", seen.unwrap_or_default())
}

enum Keeping {
    Take,
    Gone,
    Folder,
    LeaveOut(String),
}

fn keeping(repository: &RepositoryRoot, path: &RepoPath) -> Keeping {
    let Some((full, metadata)) = inside(repository, path) else {
        return Keeping::Gone;
    };
    if metadata.file_type().is_symlink() {
        return Keeping::Take;
    }
    if metadata.is_dir() {
        let is_empty = std::fs::read_dir(full).is_ok_and(|mut entries| entries.next().is_none());
        return if is_empty {
            Keeping::Gone
        } else {
            Keeping::Folder
        };
    }
    if !metadata.is_file() {
        return Keeping::LeaveOut(String::new());
    }
    if metadata.len() > MAX_KEPT_FILE_BYTES || File::open(full).is_err() {
        return Keeping::LeaveOut(stamp(&metadata));
    }
    Keeping::Take
}

pub(crate) fn read_id(said: &[u8]) -> Result<ObjectId, SourceError> {
    ObjectId::parse(trimmed(said))
        .ok_or_else(|| SourceError::GitFailed("git answered no object".into()))
}

impl Git {
    pub(crate) fn look_now(
        &self,
        repository: &RepositoryRoot,
        at: u64,
    ) -> Result<Look, SourceError> {
        let room = Room::of(self, repository)?;
        let kept = room.own().join(index_name(at));
        remove_old_indexes(room.own(), &kept, at);
        let scratch = tempfile::Builder::new()
            .prefix(&lock_name(at))
            .suffix(".lock")
            .tempfile_in(room.own())
            .map_err(went_wrong)?
            .into_temp_path();
        if copied(&kept, &scratch).is_err() {
            std::fs::remove_file(&scratch).map_err(went_wrong)?;
        }
        let look = self.look_with(&room, &scratch).or_else(|_| {
            let _ = std::fs::remove_file(&scratch);
            self.look_with(&room, &scratch)
        })?;
        let _ = std::fs::rename(&scratch, &kept);
        Ok(look)
    }

    fn look_with(&self, room: &Room<'_>, index: &Path) -> Result<Look, SourceError> {
        let repository = room.repository;
        let all_files = ["--cached", "--others", "--exclude-standard"];
        let there = self.says(
            room.beside_the_persons_index()
                .args(["ls-files", "-z"])
                .args(all_files),
        )?;
        let there_now: BTreeSet<&[u8]> = names_of(&there).collect();
        let known = self.says(room.command(index).args(["ls-files", "-z"]))?;
        let known: BTreeSet<&[u8]> = names_of(&known).collect();
        let changed = self.says(room.command(index).args(["ls-files", "-z", "--modified"]))?;
        let changed: BTreeSet<&[u8]> = names_of(&changed).collect();

        let mut gone: BTreeSet<RepoPath> = known
            .difference(&there_now)
            .copied()
            .filter_map(named)
            .collect();
        let mut takes = BTreeSet::new();
        let mut left_out: BTreeSet<RepoPath> = folders_of(&there).filter_map(named).collect();
        let mut skipped = String::new();
        for name in there_now.iter().copied() {
            if known.contains(name) && !changed.contains(name) {
                continue;
            }
            let Some(path) = named(name) else {
                skipped.push_str(&unnamed(repository, name));
                continue;
            };
            match keeping(repository, &path) {
                Keeping::Take => {
                    takes.insert(path);
                }
                Keeping::Gone => {
                    gone.insert(path);
                }
                Keeping::Folder => {
                    let inside = format!("{}/", path.as_str());
                    let mut after = there_now.range(inside.as_bytes()..);
                    if !after
                        .next()
                        .is_some_and(|next| next.starts_with(inside.as_bytes()))
                    {
                        left_out.insert(path.clone());
                    }
                    gone.insert(path);
                }
                Keeping::LeaveOut(seen) => {
                    skipped.push_str(&format!("{} {seen}\0", path.as_str()));
                    gone.insert(path.clone());
                    left_out.insert(path);
                }
            }
        }
        let update = |how: &[&str], paths: &BTreeSet<RepoPath>| {
            if paths.is_empty() {
                return Ok(Vec::new());
            }
            let mut command = room.command(index);
            command.args(["update-index", "-z"]).args(how);
            self.says(command.arg("--stdin").stdin(listed(paths)?))
        };
        update(&["--force-remove"], &gone)?;
        update(&["--add", "--remove", "--replace"], &takes)?;
        let tree = self.says(room.command(index).arg("write-tree"))?;
        let tree = read_id(&tree)?;
        let holds_something = !takes.is_empty() || known.len() > gone.len();
        if holds_something && tree.as_str() == empty_tree(repository.format) {
            return Err(SourceError::GitFailed("the index went away".into()));
        }
        let ignored = self.says(room.command(index).args([
            "status",
            "--porcelain=v1",
            "-z",
            "--ignored=matching",
            "--untracked-files=all",
            "--ignore-submodules=all",
            "--no-renames",
        ]))?;
        let ignored = ignored.split(|byte| *byte == 0);
        let ignored = ignored.filter_map(|row| row.strip_prefix(b"!! "));
        left_out.extend(ignored.map(without_slash).filter_map(named));
        Ok(Look {
            tree,
            skipped: blob_id(repository.format, skipped.as_bytes()),
            left_out,
        })
    }
}
