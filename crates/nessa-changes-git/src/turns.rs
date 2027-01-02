#![allow(clippy::disallowed_types)]

use crate::reader::{blocking, failed, inside, named, spawn_failure, trimmed, Git};
use crate::room::Room;
use crate::GitRepositoryReader;
use nessa_changes::application::{
    ChangesFuture, Look, Renames, RepositoryRoot, SourceError, Tracked, TrackedRow, TurnEnd,
    TurnKeeper, TurnStart,
};
use nessa_changes::domain::{
    blob_id, KeptFiles, KeptTurn, ObjectId, OwnFiles, RepoPath, TurnCounts, TurnName,
    MAX_KEPT_FILE_BYTES,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[cfg(unix)]
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io::{Seek, Write};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

const KEPT_UNDER: &str = "refs/nessa/turns";
const KEPT_INDEX: &str = "nessa-turns-index";
const INDEX_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const LOCK_AGE_MS: u64 = 24 * 60 * 60 * 1000;
const LEFT_OUT: &str = "left-out";
#[derive(Serialize, Deserialize)]
struct Note {
    root: String,
    execution: String,
    started: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unkept: Option<bool>,
    #[serde(default = "whole")]
    whole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skipped: Option<String>,
    #[serde(default)]
    left_out: bool,
    #[serde(default)]
    resumed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<EndNote>,
}

#[derive(Serialize, Deserialize)]
struct EndNote {
    ended: u64,
    files: u64,
    additions: u64,
    deletions: u64,
    others: u64,
}

fn whole() -> bool {
    true
}

impl Note {
    fn of(repository: &RepositoryRoot, execution: String, started: u64) -> Self {
        Self {
            root: repository.root.to_string_lossy().into_owned(),
            execution,
            started,
            unkept: None,
            whole: true,
            skipped: None,
            left_out: false,
            resumed: false,
            end: None,
        }
    }
}

struct Found {
    turn: KeptTurn,
    commit: ObjectId,
    note: Note,
    parents: Vec<ObjectId>,
}

fn place(turn: &TurnName) -> String {
    format!("{KEPT_UNDER}/{}/{}", turn.chat(), turn.turn())
}

fn kept_as(note: &Note) -> Result<String, SourceError> {
    serde_json::to_string(note).map_err(|error| SourceError::GitFailed(error.to_string()))
}

fn went_wrong(error: std::io::Error) -> SourceError {
    SourceError::GitFailed(error.to_string())
}

fn is_under(paths: &BTreeSet<RepoPath>, path: &RepoPath) -> bool {
    let path = path.as_str();
    let folders = path.match_indices('/').map(|(at, _)| &path[..at]);
    folders
        .chain([path])
        .filter_map(RepoPath::parse)
        .any(|each| paths.contains(&each))
}

fn is_still_there(repository: &RepositoryRoot, path: &RepoPath) -> bool {
    inside(repository, path).is_some_and(|(_, metadata)| !metadata.is_dir())
}

fn index_name(at: u64) -> String {
    format!("{KEPT_INDEX}-{}", at / INDEX_AGE_MS)
}

fn is_abandoned(lock: &Path, at: u64) -> bool {
    let written = std::fs::metadata(lock).and_then(|lock| lock.modified());
    let written = written
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    written.is_some_and(|written| written.as_millis() + u128::from(LOCK_AGE_MS) < u128::from(at))
}

fn remove_old_indexes(folder: &Path, kept: &Path, at: u64) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(KEPT_INDEX) || entry.path() == kept {
            continue;
        }
        if !name.ends_with(".lock") || is_abandoned(&entry.path(), at) {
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

fn listed(paths: &BTreeSet<RepoPath>) -> Result<File, SourceError> {
    let mut list = tempfile::tempfile().map_err(went_wrong)?;
    for path in paths {
        list.write_all(path.as_str().as_bytes())
            .and_then(|()| list.write_all(&[0]))
            .map_err(went_wrong)?;
    }
    list.rewind().map_err(went_wrong)?;
    Ok(list)
}

fn names_of(output: &[u8]) -> impl Iterator<Item = &[u8]> {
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
        return Keeping::Gone;
    }
    if !metadata.is_file() {
        return Keeping::LeaveOut(String::new());
    }
    if metadata.len() > MAX_KEPT_FILE_BYTES || File::open(full).is_err() {
        return Keeping::LeaveOut(stamp(&metadata));
    }
    Keeping::Take
}

impl Git {
    fn indexed(&self, repository: &RepositoryRoot, index: &Path) -> Command {
        let mut command = self.command(&repository.root, Some(repository.format));
        command.args(["-c", "core.splitIndex=false"]);
        command.env("GIT_INDEX_FILE", index);
        command
    }

    pub(crate) fn says(&self, command: &mut Command) -> Result<Vec<u8>, SourceError> {
        self.checked()?;
        let output = command.output().map_err(spawn_failure)?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(failed(&output.stderr))
        }
    }

    fn look_now(&self, repository: &RepositoryRoot, at: u64) -> Result<Look, SourceError> {
        let room = Room::of(self, repository)?;
        let kept = room.own().join(index_name(at));
        remove_old_indexes(room.own(), &kept, at);
        let scratch = tempfile::Builder::new()
            .prefix(KEPT_INDEX)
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
        for name in there_now {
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
            tree: read_id(&tree)?,
            skipped: blob_id(repository.format, skipped.as_bytes()),
            left_out,
        })
    }

    fn commit_tree(
        &self,
        repository: &RepositoryRoot,
        tree: &ObjectId,
        parents: &[&ObjectId],
        note: &str,
    ) -> Result<ObjectId, SourceError> {
        let mut command = self.command(&repository.root, Some(repository.format));
        for (name, value) in [("NAME", "Nessa"), ("EMAIL", "nessa@localhost")] {
            command.env(format!("GIT_AUTHOR_{name}"), value);
            command.env(format!("GIT_COMMITTER_{name}"), value);
        }
        command.args(["-c", "i18n.commitEncoding=UTF-8"]);
        command.args(["-c", "commit.gpgSign=false"]);
        command.args(["commit-tree", tree.as_str(), "-m", note]);
        for parent in parents {
            command.args(["-p", parent.as_str()]);
        }
        read_id(&self.says(&mut command)?)
    }

    fn point(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        to: &ObjectId,
        from: Option<&ObjectId>,
    ) -> Result<(), SourceError> {
        let never = "0".repeat(repository.format.hex_len());
        let from = from.map_or(never.as_str(), ObjectId::as_str);
        let place = place(turn);
        let moved = ["update-ref", "--no-deref", &place, to.as_str(), from];
        self.says(
            self.command(&repository.root, Some(repository.format))
                .args(moved),
        )?;
        Ok(())
    }

    fn found(&self, repository: &RepositoryRoot, under: &str) -> Result<Vec<Found>, SourceError> {
        let listed = self.says(
            self.command(&repository.root, Some(repository.format))
                .args([
                    "for-each-ref",
                    "--format=%(refname)%00%(objectname)%00%(parent)%00%(contents:subject)",
                    under,
                ]),
        )?;
        let listed = String::from_utf8_lossy(&listed);
        let mut found: Vec<Found> = listed.lines().filter_map(read_turn).collect();
        found.sort_by(|a, b| (a.turn.started, &a.turn.name).cmp(&(b.turn.started, &b.turn.name)));
        Ok(found)
    }

    fn one(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
    ) -> Result<Option<Found>, SourceError> {
        Ok(self.found(repository, &place(turn))?.pop())
    }

    fn keep_left_out(
        &self,
        repository: &RepositoryRoot,
        left_out: &BTreeSet<RepoPath>,
    ) -> Result<ObjectId, SourceError> {
        let list = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["hash-object", "-w", "--stdin", "--no-filters"])
                .stdin(listed(left_out)?),
        )?;
        let mut entry = tempfile::tempfile().map_err(went_wrong)?;
        write!(entry, "100644 blob {}\t{LEFT_OUT}\0", trimmed(&list))
            .and_then(|()| entry.rewind())
            .map_err(went_wrong)?;
        let tree = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["mktree", "-z"])
                .stdin(entry),
        )?;
        self.commit_tree(repository, &read_id(&tree)?, &[], LEFT_OUT)
    }

    fn left_out_at(
        &self,
        repository: &RepositoryRoot,
        start: &Found,
    ) -> Result<BTreeSet<RepoPath>, SourceError> {
        let Some(kept) = start.parents.first().filter(|_| start.note.left_out) else {
            return Ok(BTreeSet::new());
        };
        let list = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["cat-file", "blob", &format!("{kept}:{LEFT_OUT}")]),
        )?;
        Ok(names_of(&list).filter_map(named).collect())
    }

    fn resume_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
    ) -> Result<bool, SourceError> {
        let Some(last) = self.one(repository, turn)? else {
            return Ok(false);
        };
        let Some(start) = last.parents.first().filter(|_| last.note.end.is_some()) else {
            return Ok(true);
        };
        let kept = last.note.left_out.then(|| format!("{start}^1"));
        let kept = kept.map(|kept| {
            let read = self.says(
                self.command(&repository.root, Some(repository.format))
                    .args(["rev-parse", "--verify", &kept]),
            );
            read.and_then(|read| read_id(&read))
        });
        let kept = kept.transpose()?;
        let note = Note {
            resumed: true,
            end: None,
            ..last.note
        };
        let parents: Vec<&ObjectId> = kept.iter().chain([&last.commit]).collect();
        let tree = ObjectId::parse(trimmed(
            &self.says(
                self.command(&repository.root, Some(repository.format))
                    .args(["rev-parse", "--verify", &format!("{start}^{{tree}}")]),
            )?,
        ));
        let tree = tree.ok_or_else(|| SourceError::GitFailed("no tree".into()))?;
        let commit = self.commit_tree(repository, &tree, &parents, &kept_as(&note)?)?;
        self.point(repository, turn, &commit, Some(&last.commit))?;
        Ok(true)
    }

    fn mark_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        start: TurnStart,
    ) -> Result<(), SourceError> {
        let before = self.one(repository, turn)?;
        if before
            .as_ref()
            .is_some_and(|before| before.note.unkept == Some(true))
        {
            return Ok(());
        }
        let started = before.as_ref().map(|before| before.note.started);
        let note = Note {
            unkept: Some(true),
            ..Note::of(
                repository,
                start.execution,
                started.unwrap_or(start.started),
            )
        };
        let nothing = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["hash-object", "-t", "tree", "-w", "--stdin"])
                .stdin(tempfile::tempfile().map_err(went_wrong)?),
        )?;
        let commit = self.commit_tree(repository, &read_id(&nothing)?, &[], &kept_as(&note)?)?;
        let before = before.as_ref().map(|before| &before.commit);
        self.point(repository, turn, &commit, before)
    }

    fn start_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        start: TurnStart,
        look: &Look,
    ) -> Result<(), SourceError> {
        let marked = self.one(repository, turn)?;
        let marked = marked.filter(|marked| marked.note.unkept == Some(true));
        let has_left_out = !look.left_out.is_empty();
        let note = Note {
            skipped: Some(look.skipped.to_string()),
            left_out: has_left_out,
            ..Note::of(repository, start.execution, start.started)
        };
        let left_out = has_left_out.then(|| self.keep_left_out(repository, &look.left_out));
        let left_out = left_out.transpose()?;
        let parents: Vec<&ObjectId> = left_out.iter().collect();
        let commit = self.commit_tree(repository, &look.tree, &parents, &kept_as(&note)?)?;
        let marked = marked.as_ref().map(|marked| &marked.commit);
        self.point(repository, turn, &commit, marked)
    }

    fn end_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        end: TurnEnd,
        look: &Look,
    ) -> Result<(), SourceError> {
        let before = self.one(repository, turn)?;
        let can_end = |before: &Found| before.note.unkept.is_none() && before.note.end.is_none();
        let Some(before) = before.filter(can_end) else {
            let start = TurnStart {
                execution: end.execution,
                started: end.ended,
            };
            return self.mark_now(repository, turn, start);
        };
        let start = before.commit.clone();
        let left_out = self.left_out_at(repository, &before)?;
        let changed = self.between_now(repository, &start, &look.tree, Renames::Apart)?;
        let (not_kept, changed): (Vec<_>, Vec<_>) = changed.rows.into_iter().partition(|row| {
            (row.old_blob.is_none() && is_under(&left_out, &row.path))
                || (row.new_blob.is_none() && is_still_there(repository, &row.path))
        });
        let (mine, others) = match end.own {
            OwnFiles::All => (changed, Vec::new()),
            OwnFiles::Only(mut own) => {
                if let Some(earlier) = before.parents.last().filter(|_| before.note.resumed) {
                    let earlier = self.between_now(repository, &start, earlier, Renames::Apart)?;
                    own.extend(earlier.rows.into_iter().map(|row| row.path));
                }
                changed.into_iter().partition(|row| {
                    own.contains(&row.path) || (row.new_blob.is_none() && is_under(&own, &row.path))
                })
            }
        };
        let to = self.with_rows(repository, &start, &mine)?;
        let counted = self.between_now(repository, &start, &to, Renames::Found)?;
        let note = Note {
            execution: end.execution,
            end: Some(EndNote {
                ended: end.ended,
                files: counted.rows.len() as u64,
                additions: counted.rows.iter().map(|row| row.additions).sum(),
                deletions: counted.rows.iter().map(|row| row.deletions).sum(),
                others: others.len() as u64,
            }),
            whole: before.note.whole
                && before.note.skipped.as_deref() == Some(look.skipped.as_str())
                && !counted.left_out
                && not_kept.is_empty(),
            ..before.note
        };
        let note = kept_as(&note)?;
        let everything = if others.is_empty() {
            None
        } else {
            let tree = self.with_rows(repository, &to, &others)?;
            Some(self.commit_tree(repository, &tree, &[&start], &note)?)
        };
        let parents: Vec<&ObjectId> = std::iter::once(&start).chain(&everything).collect();
        let commit = self.commit_tree(repository, &to, &parents, &note)?;
        self.point(repository, turn, &commit, Some(&before.commit))
    }

    fn with_rows(
        &self,
        repository: &RepositoryRoot,
        start: &ObjectId,
        rows: &[TrackedRow],
    ) -> Result<ObjectId, SourceError> {
        let scratch = tempfile::tempdir().map_err(went_wrong)?;
        let index = scratch.path().join("index");
        self.says(
            self.indexed(repository, &index)
                .args(["read-tree", start.as_str()]),
        )?;
        let none = "0".repeat(repository.format.hex_len());
        let mut list = tempfile::tempfile().map_err(went_wrong)?;
        for is_gone in [true, false] {
            for row in rows.iter().filter(|row| row.new_blob.is_none() == is_gone) {
                let blob = row
                    .new_blob
                    .as_ref()
                    .map_or(none.as_str(), ObjectId::as_str);
                write!(list, "{:o} {blob}\t{}\0", row.new_mode, row.path.as_str())
                    .map_err(went_wrong)?;
            }
        }
        list.rewind().map_err(went_wrong)?;
        self.says(
            self.indexed(repository, &index)
                .args(["update-index", "-z", "--add", "--replace", "--index-info"])
                .stdin(list),
        )?;
        let tree = self.says(self.indexed(repository, &index).arg("write-tree"))?;
        read_id(&tree)
    }

    fn between_now(
        &self,
        repository: &RepositoryRoot,
        from: &ObjectId,
        to: &ObjectId,
        renames: Renames,
    ) -> Result<Tracked, SourceError> {
        let renames: &[&str] = match renames {
            Renames::Found => &["-M", "--find-renames=50%", "-l", "1000"],
            Renames::Apart => &["--no-renames"],
        };
        self.diff(repository, renames, &[from.as_str(), to.as_str()])
    }

    fn forget_now(
        &self,
        repository: &RepositoryRoot,
        turns: &[TurnName],
    ) -> Result<(), SourceError> {
        let mut list = tempfile::tempfile().map_err(went_wrong)?;
        for turn in turns {
            write!(list, "delete {}\0\0", place(turn)).map_err(went_wrong)?;
        }
        list.rewind().map_err(went_wrong)?;
        self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["update-ref", "--no-deref", "-z", "--stdin"])
                .stdin(list),
        )?;
        Ok(())
    }
}

fn read_id(said: &[u8]) -> Result<ObjectId, SourceError> {
    ObjectId::parse(trimmed(said))
        .ok_or_else(|| SourceError::GitFailed("git answered no object".into()))
}

fn read_turn(line: &str) -> Option<Found> {
    let mut parts = line.splitn(4, '\0');
    let (name, commit) = (parts.next()?, ObjectId::parse(parts.next()?)?);
    let parents = parts.next()?.split_whitespace().map(ObjectId::parse);
    let parents: Vec<ObjectId> = parents.collect::<Option<_>>()?;
    let note: Note = serde_json::from_str(parts.next()?).ok()?;
    let (chat, turn) = name
        .strip_prefix(KEPT_UNDER)?
        .strip_prefix('/')?
        .split_once('/')?;
    let kept = note.end.as_ref().zip(parents.first());
    let kept = kept.map(|(end, from)| KeptFiles {
        from: from.clone(),
        to: commit.clone(),
        everything: parents.get(1).cloned(),
        ended: end.ended,
        counts: TurnCounts {
            files: end.files,
            additions: end.additions,
            deletions: end.deletions,
            others: end.others,
        },
        is_whole: note.whole,
    });
    Some(Found {
        turn: KeptTurn {
            name: TurnName::new(chat, turn)?,
            execution: note.execution.clone(),
            root: PathBuf::from(&note.root),
            started: note.started,
            kept,
        },
        commit,
        note,
        parents,
    })
}

impl TurnKeeper for GitRepositoryReader {
    fn look<'a>(&'a self, repository: &'a RepositoryRoot, at: u64) -> ChangesFuture<'a, Look> {
        let (git, repository) = (self.0.clone(), repository.clone());
        Box::pin(blocking(move || git.look_now(&repository, at)))
    }

    fn keep_start<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let (turn, look) = (turn.clone(), look.clone());
        Box::pin(blocking(move || {
            git.start_now(&repository, &turn, start, &look)
        }))
    }

    fn keep_end<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        end: TurnEnd,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let (turn, look) = (turn.clone(), look.clone());
        Box::pin(blocking(move || {
            git.end_now(&repository, &turn, end, &look)
        }))
    }

    fn mark<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
    ) -> ChangesFuture<'a, ()> {
        let (git, repository, turn) = (self.0.clone(), repository.clone(), turn.clone());
        Box::pin(blocking(move || git.mark_now(&repository, &turn, start)))
    }

    fn resume<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
    ) -> ChangesFuture<'a, bool> {
        let (git, repository, turn) = (self.0.clone(), repository.clone(), turn.clone());
        Box::pin(blocking(move || git.resume_now(&repository, &turn)))
    }

    fn turns<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        chat: Option<&'a str>,
    ) -> ChangesFuture<'a, Vec<KeptTurn>> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let under = chat.map_or(KEPT_UNDER.to_owned(), |chat| format!("{KEPT_UNDER}/{chat}"));
        Box::pin(blocking(move || {
            let found = git.found(&repository, &under)?;
            Ok(found.into_iter().map(|found| found.turn).collect())
        }))
    }

    fn between<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        from: &'a ObjectId,
        to: &'a ObjectId,
        renames: Renames,
    ) -> ChangesFuture<'a, Tracked> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let (from, to) = (from.clone(), to.clone());
        Box::pin(blocking(move || {
            git.between_now(&repository, &from, &to, renames)
        }))
    }

    fn forget<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turns: &'a [TurnName],
    ) -> ChangesFuture<'a, ()> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let turns = turns.to_vec();
        Box::pin(blocking(move || git.forget_now(&repository, &turns)))
    }
}

#[cfg(test)]
#[path = "../tests/turns.rs"]
mod tests;
