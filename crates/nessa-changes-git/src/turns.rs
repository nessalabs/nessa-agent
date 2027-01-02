#![allow(clippy::disallowed_types)]

use crate::reader::{blocking, failed, inside, named, spawn_failure, trimmed, Git};
use crate::GitRepositoryReader;
use nessa_changes::application::{
    ChangesFuture, Look, RepositoryRoot, SourceError, Tracked, TurnEnd, TurnKeeper, TurnStart,
};
use nessa_changes::domain::{
    KeptFiles, KeptTurn, ObjectId, OwnFiles, RepoPath, TurnCounts, TurnName, MAX_KEPT_FILE_BYTES,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{ErrorKind, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const KEPT_UNDER: &str = "refs/nessa/turns";
const KEPT_INDEX: &str = "nessa-turns-index";
const OWN_INDEX: [&str; 4] = [
    "-c",
    "core.splitIndex=false",
    "-c",
    "core.untrackedCache=false",
];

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

fn paths_of(output: &[u8]) -> impl Iterator<Item = Option<RepoPath>> + '_ {
    output
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
        .map(named)
}

enum Keeping {
    Take,
    Gone,
    LeaveOut,
}

fn keeping(repository: &RepositoryRoot, path: &RepoPath) -> Keeping {
    let Some((full, metadata)) = inside(repository, path) else {
        return Keeping::Gone;
    };
    if metadata.file_type().is_symlink() {
        return Keeping::Take;
    }
    if !metadata.is_file() {
        return Keeping::LeaveOut;
    }
    if metadata.len() > MAX_KEPT_FILE_BYTES || File::open(full).is_err() {
        return Keeping::LeaveOut;
    }
    Keeping::Take
}

impl Git {
    fn indexed(&self, repository: &RepositoryRoot, index: &Path) -> Command {
        let mut command = self.command(&repository.root, Some(repository.format));
        command.args(OWN_INDEX).env("GIT_INDEX_FILE", index);
        command
    }

    fn says(&self, command: &mut Command) -> Result<Vec<u8>, SourceError> {
        self.checked()?;
        let output = command.output().map_err(spawn_failure)?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(failed(&output.stderr))
        }
    }

    fn look_now(&self, repository: &RepositoryRoot) -> Result<Look, SourceError> {
        let own = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["rev-parse", "--absolute-git-dir"]),
        )?;
        let own = PathBuf::from(trimmed(&own));
        let kept = own.join(KEPT_INDEX);
        let scratch = tempfile::Builder::new()
            .prefix(KEPT_INDEX)
            .suffix(".lock")
            .tempfile_in(&own)
            .map_err(went_wrong)?
            .into_temp_path();
        std::fs::remove_file(&scratch).map_err(went_wrong)?;
        match std::fs::copy(&kept, &scratch) {
            Ok(_) => {
                let written = std::fs::metadata(&kept).and_then(|kept| kept.modified());
                let copy = File::options().write(true).open(&scratch);
                copy.and_then(|copy| copy.set_modified(written?))
                    .map_err(went_wrong)?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(went_wrong(error)),
        }
        let look = self.look_with(repository, &scratch)?;
        if scratch.exists() {
            std::fs::rename(&scratch, &kept).map_err(went_wrong)?;
        }
        Ok(look)
    }

    fn look_with(&self, repository: &RepositoryRoot, index: &Path) -> Result<Look, SourceError> {
        let changed = self.says(self.indexed(repository, index).args([
            "ls-files",
            "--modified",
            "--others",
            "--exclude-standard",
            "-z",
        ]))?;
        let ignored_but_tracked = self.says(
            self.command(&repository.root, Some(repository.format))
                .args(["ls-files", "-i", "-c", "--exclude-standard", "-z"]),
        )?;
        let mut is_whole = true;
        let mut takes = BTreeSet::new();
        for path in paths_of(&changed).chain(paths_of(&ignored_but_tracked)) {
            let Some(path) = path else {
                is_whole = false;
                continue;
            };
            match keeping(repository, &path) {
                Keeping::Take | Keeping::Gone => {
                    takes.insert(path);
                }
                Keeping::LeaveOut => is_whole = false,
            }
        }
        if !takes.is_empty() {
            self.says(
                self.indexed(repository, index)
                    .args([
                        "update-index",
                        "-z",
                        "--add",
                        "--remove",
                        "--replace",
                        "--stdin",
                    ])
                    .stdin(listed(&takes)?),
            )?;
        }
        let tree = self.says(self.indexed(repository, index).arg("write-tree"))?;
        Ok(Look {
            tree: read_id(&tree)?,
            is_whole,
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

    fn start_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        start: TurnStart,
        look: Option<&Look>,
    ) -> Result<(), SourceError> {
        let note = Note {
            root: repository.root.to_string_lossy().into_owned(),
            execution: start.execution,
            started: start.started,
            unkept: look.is_none().then_some(true),
            whole: look.is_none_or(|look| look.is_whole),
            end: None,
        };
        let nothing;
        let tree = match look {
            Some(look) => &look.tree,
            None => {
                nothing = ObjectId::parse(crate::reader::empty_tree(repository.format))
                    .ok_or_else(|| SourceError::GitFailed("no empty tree".into()))?;
                let made = tempfile::tempfile().map_err(went_wrong)?;
                self.says(
                    self.command(&repository.root, Some(repository.format))
                        .args(["hash-object", "-t", "tree", "-w", "--stdin"])
                        .stdin(made),
                )?;
                &nothing
            }
        };
        let commit = self.commit_tree(repository, tree, &[], &kept_as(&note)?)?;
        self.point(repository, turn, &commit, None)
    }

    fn end_now(
        &self,
        repository: &RepositoryRoot,
        turn: &TurnName,
        end: TurnEnd,
        look: &Look,
    ) -> Result<(), SourceError> {
        let Some(before) = self.one(repository, turn)? else {
            return Ok(());
        };
        if before.note.unkept == Some(true) {
            return Ok(());
        }
        let start = before.parents.first().unwrap_or(&before.commit).clone();
        let (to, others) = match end.own {
            OwnFiles::All => (look.tree.clone(), 0),
            OwnFiles::Only(mut own) => {
                if !before.parents.is_empty() {
                    let earlier = self.between_now(repository, &start, &before.commit, false)?;
                    own.extend(earlier.rows.into_iter().map(|row| row.path));
                }
                self.own_tree(repository, &start, &look.tree, &own)?
            }
        };
        let counted = self.between_now(repository, &start, &to, true)?;
        let note = Note {
            execution: end.execution,
            end: Some(EndNote {
                ended: end.ended,
                files: counted.rows.len() as u64,
                additions: counted.rows.iter().map(|row| row.additions).sum(),
                deletions: counted.rows.iter().map(|row| row.deletions).sum(),
                others,
            }),
            whole: before.note.whole && look.is_whole && !counted.left_out,
            ..before.note
        };
        let note = kept_as(&note)?;
        let everything = match others {
            0 => None,
            _ => Some(self.commit_tree(repository, &look.tree, &[&start], &note)?),
        };
        let parents: Vec<&ObjectId> = std::iter::once(&start).chain(&everything).collect();
        let commit = self.commit_tree(repository, &to, &parents, &note)?;
        self.point(repository, turn, &commit, Some(&before.commit))
    }

    fn own_tree(
        &self,
        repository: &RepositoryRoot,
        start: &ObjectId,
        end: &ObjectId,
        own: &BTreeSet<RepoPath>,
    ) -> Result<(ObjectId, u64), SourceError> {
        let changed = self.between_now(repository, start, end, false)?;
        let (mine, others): (Vec<_>, Vec<_>) = changed
            .rows
            .into_iter()
            .partition(|row| own.contains(&row.path));
        let scratch = tempfile::tempdir().map_err(went_wrong)?;
        let index = scratch.path().join("index");
        self.says(
            self.indexed(repository, &index)
                .args(["read-tree", start.as_str()]),
        )?;
        let none = "0".repeat(repository.format.hex_len());
        let mut list = tempfile::tempfile().map_err(went_wrong)?;
        for is_gone in [true, false] {
            for row in mine.iter().filter(|row| row.new_blob.is_none() == is_gone) {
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
        Ok((read_id(&tree)?, others.len() as u64))
    }

    fn between_now(
        &self,
        repository: &RepositoryRoot,
        from: &ObjectId,
        to: &ObjectId,
        with_renames: bool,
    ) -> Result<Tracked, SourceError> {
        let renames: &[&str] = if with_renames {
            &["-M", "--find-renames=50%", "-l", "1000"]
        } else {
            &["--no-renames"]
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
    fn look<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, Look> {
        let (git, repository) = (self.0.clone(), repository.clone());
        Box::pin(blocking(move || git.look_now(&repository)))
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
            git.start_now(&repository, &turn, start, Some(&look))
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

    fn note_unkept<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
    ) -> ChangesFuture<'a, ()> {
        let (git, repository, turn) = (self.0.clone(), repository.clone(), turn.clone());
        Box::pin(blocking(move || {
            git.start_now(&repository, &turn, start, None)
        }))
    }

    fn is_started<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
    ) -> ChangesFuture<'a, bool> {
        let (git, repository, turn) = (self.0.clone(), repository.clone(), turn.clone());
        Box::pin(blocking(move || Ok(git.one(&repository, &turn)?.is_some())))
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
    ) -> ChangesFuture<'a, Tracked> {
        let (git, repository) = (self.0.clone(), repository.clone());
        let (from, to) = (from.clone(), to.clone());
        Box::pin(blocking(move || {
            git.between_now(&repository, &from, &to, true)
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
