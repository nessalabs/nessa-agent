use super::{git_failed, refused, unless_absent, words, GitWorktrees};
use crate::{
    application::{CarriesWork, Combined, Dividers, HeldWork, Merge, Moved, Worktrees},
    domain::AwayError,
};
use async_trait::async_trait;
use std::path::{Path, PathBuf};

const NESSA_MADE_IT: [&str; 4] = ["-c", "user.name=Nessa", "-c", "user.email=nessa@localhost"];

const AS_NESSA_MERGES: [&str; 6] = [
    "-c",
    "merge.default=text",
    "-c",
    "merge.conflictStyle=merge",
    "-c",
    "pull.twohead=ort",
];

const QUIETLY: [&str; 6] = [
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
    "-c",
    "protocol.version=2",
];

const NOT_FINISHED: [&str; 7] = [
    "BISECT_LOG",
    "CHERRY_PICK_HEAD",
    "MERGE_HEAD",
    "REVERT_HEAD",
    "rebase-apply",
    "rebase-merge",
    "sequencer",
];

const AT_WORK_THERE: [&str; 4] = [
    "MERGE_HEAD exists",
    "CHERRY_PICK_HEAD exists",
    "unmerged files",
    "index.lock",
];

impl GitWorktrees {
    async fn signed(&self, at: &Path) -> Result<Vec<&'static str>, AwayError> {
        for part in ["user.name", "user.email"] {
            if self.answers(at, &["config", part]).await?.is_none() {
                return Ok(NESSA_MADE_IT.to_vec());
            }
        }
        Ok(Vec::new())
    }

    async fn moves(
        &self,
        project: &Path,
        branch: &str,
        args: &[&str],
    ) -> Result<String, AwayError> {
        let ran = self
            .git(project)
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", format!("branch.{branch}.mergeoptions"))
            .env("GIT_CONFIG_VALUE_0", "")
            .args(QUIETLY)
            .args(AS_NESSA_MERGES)
            .args(args)
            .output()
            .await
            .map_err(git_failed)?;
        Ok(String::from_utf8_lossy(&ran.stderr).into_owned())
    }

    async fn is_at_work(&self, project: &Path) -> Result<bool, AwayError> {
        let own = words(["rev-parse", "--absolute-git-dir"]);
        let own = PathBuf::from(self.run(project, None, own).await?);
        for sign in NOT_FINISHED {
            if unless_absent(own.join(sign).symlink_metadata())?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) async fn is_out_elsewhere(
        &self,
        project: &Path,
        branch: &str,
    ) -> Result<bool, AwayError> {
        let here = project.canonicalize().map_err(git_failed)?;
        let listed = words(["worktree", "list", "--porcelain", "-z"]);
        let listed = self.run(project, None, listed).await?;
        let on_it = format!("branch refs/heads/{branch}");
        let mut folder = None;
        for line in listed.split('\0') {
            if let Some(path) = line.strip_prefix("worktree ") {
                folder = Path::new(path).canonicalize().ok();
            } else if line == on_it && folder.as_ref().is_some_and(|folder| *folder != here) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn what_became(
        &self,
        project: &Path,
        branch: &str,
        (from, to): (&str, &str),
        said: &str,
    ) -> Result<Moved, AwayError> {
        let tip = self.tip(project, branch).await?;
        match tip.as_deref() {
            Some(tip) if tip == from => {}
            Some(tip) if self.has_commit(project, tip, to).await? => {
                let made = format!("{from}..{tip}");
                let made = words(["rev-list", "--first-parent", &made]);
                let made = self.run(project, None, made).await?;
                return if made.lines().any(|commit| commit == to) {
                    Ok(Moved::There)
                } else {
                    Err(git_failed("Git combined the work in another way"))
                };
            }
            _ => return Ok(Moved::NoLongerFrom),
        }
        let in_the_way = said.lines().filter_map(|line| line.strip_prefix('\t'));
        let in_the_way: Vec<String> = in_the_way.map(str::to_owned).collect();
        if !in_the_way.is_empty() {
            return Ok(Moved::InTheWay(in_the_way));
        }
        if said.contains("refusing to fetch into") {
            return Ok(Moved::OutElsewhere);
        }
        if AT_WORK_THERE.iter().any(|sign| said.contains(sign)) {
            return Ok(Moved::GitAtWork);
        }
        Err(refused(said.as_bytes()))
    }
}

#[async_trait]
impl CarriesWork for GitWorktrees {
    async fn is_not_whole(&self, folder: &Path) -> Result<Option<HeldWork>, AwayError> {
        if folder.join(".git").symlink_metadata().is_err() {
            return Ok(Some(HeldWork::NotWhole));
        }
        let unmerged = words(["ls-files", "--unmerged"]);
        if self.is_at_work(folder).await? || !self.run(folder, None, unmerged).await?.is_empty() {
            return Ok(Some(HeldWork::GitAtWork));
        }
        let unknown = [
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            ":/",
        ];
        let unknown = self.run(folder, None, words(unknown)).await?;
        for path in unknown.split('\0') {
            let bare = path.strip_suffix("HEAD").map(|inside| folder.join(inside));
            let is_bare = match bare {
                Some(place) => unless_absent(place.join("objects").metadata())?.is_some(),
                None => false,
            };
            if is_bare || path.ends_with('/') {
                return Ok(Some(HeldWork::OtherRepository));
            }
        }
        let listed = self.listed(folder).await?;
        Ok(if listed.fills_a_submodule {
            Some(HeldWork::OtherRepository)
        } else {
            listed.hides_changes.then_some(HeldWork::NoCommit)
        })
    }

    async fn has_open_changes(&self, folder: &Path) -> Result<bool, AwayError> {
        let open = words(["status", "--porcelain", "--ignore-submodules=none"]);
        Ok(!self.run(folder, None, open).await?.is_empty())
    }

    async fn tree_with_open_changes(&self, folder: &Path) -> Result<Option<String>, AwayError> {
        self.run(folder, None, words(["add", "--all", "--", ":/"]))
            .await?;
        let open = self.run(folder, None, words(["write-tree"])).await?;
        let saved = words(["rev-parse", "--verify", "HEAD^{tree}"]);
        let saved = self.run(folder, None, saved).await?;
        Ok((open != saved).then_some(open))
    }

    async fn swap_branch(
        &self,
        project: &Path,
        branch: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, AwayError> {
        let own = format!("refs/heads/{branch}");
        let why = "commit: Nessa saved the chat's work";
        let swap = words(["update-ref", "-m", why, &own, to, from]);
        let swapped = self.run(project, None, swap).await;
        match self.tip(project, branch).await?.as_deref() {
            Some(tip) if tip == from => swapped.map(|_| false),
            Some(tip) => self.has_commit(project, tip, to).await,
            _ => Ok(false),
        }
    }

    async fn tip(&self, project: &Path, branch: &str) -> Result<Option<String>, AwayError> {
        let named = format!("refs/heads/{branch}");
        let tip = ["rev-parse", "--verify", "--quiet", &named];
        self.answers(project, &tip).await
    }

    async fn has_commit(&self, project: &Path, tip: &str, commit: &str) -> Result<bool, AwayError> {
        let is_known = self.answers(project, &["cat-file", "-e", commit]).await?;
        if is_known.is_none() {
            return Ok(false);
        }
        let held = ["merge-base", "--is-ancestor", commit, tip];
        Ok(self.answers(project, &held).await?.is_some())
    }

    async fn shared(
        &self,
        project: &Path,
        one: &str,
        other: &str,
    ) -> Result<Option<String>, AwayError> {
        self.answers(project, &["merge-base", one, other]).await
    }

    async fn combine(&self, project: &Path, merge: Merge<'_>) -> Result<Combined, AwayError> {
        let mut command = self.git(project);
        command.args(AS_NESSA_MERGES);
        command.args(["merge-tree", "--write-tree", "--name-only"]);
        command.args(["--no-messages", "-z"]);
        if let Some(base) = merge.base {
            command.arg(format!("--merge-base={base}"));
        }
        let ran = command.args([merge.ours, merge.theirs]).output().await;
        let ran = ran.map_err(git_failed)?;
        let said = String::from_utf8_lossy(&ran.stdout);
        let mut said = said.split('\0').filter(|part| !part.is_empty());
        match (ran.status.code(), said.next()) {
            (Some(0), Some(tree)) => Ok(Combined::Tree(tree.trim().to_owned())),
            (Some(1), Some(tree)) => Ok(Combined::Conflict {
                tree: tree.trim().to_owned(),
                files: said.map(str::to_owned).collect(),
            }),
            _ => Err(refused(&ran.stderr)),
        }
    }

    async fn marked(
        &self,
        folder: &Path,
        saved: Option<&str>,
        [ours, theirs]: [&str; 2],
    ) -> Result<Vec<String>, AwayError> {
        let marks = format!("^(<+|>+) ({ours}|{theirs})");
        let mut command = self.git(folder);
        command.args(["grep", "--no-color", "--no-recurse-submodules"]);
        command.args(["--full-name", "-l", "-z"]);
        if saved.is_none() {
            command.arg("--untracked");
        }
        command.args(["-E", "-e", &marks]);
        command.args(saved);
        let ran = command.args(["--", ":/"]).output().await;
        let ran = ran.map_err(git_failed)?;
        if !matches!(ran.status.code(), Some(0 | 1)) || !ran.stderr.is_empty() {
            return Err(refused(&ran.stderr));
        }
        let before = saved.map_or_else(String::new, |saved| format!("{saved}:"));
        let said = String::from_utf8_lossy(&ran.stdout);
        let files = said.split('\0').filter(|file| !file.is_empty());
        let files = files.map(|file| file.strip_prefix(&before).unwrap_or(file).to_owned());
        Ok(files.collect())
    }

    async fn dividers(
        &self,
        folder: &Path,
        commit: &str,
        [ours, _]: [&str; 2],
    ) -> Result<Dividers, AwayError> {
        let starts = format!("^<+ {ours}");
        let mut command = self.git(folder);
        command.args(["grep", "--no-color", "--no-recurse-submodules"]);
        command.args(["--no-line-number", "--no-column", "-a", "-h", "-E"]);
        command.args(["-e", "^=+[[:space:]]*$", "-e", &starts]);
        let ran = command.args([commit, "--", ":/"]).output().await;
        let ran = ran.map_err(git_failed)?;
        if !matches!(ran.status.code(), Some(0 | 1)) || !ran.stderr.is_empty() {
            return Err(refused(&ran.stderr));
        }
        let lines = ran.stdout.split(|byte| *byte == b'\n');
        let wide = |sign: u8| {
            let width = move |line: &[u8]| line.iter().take_while(|byte| **byte == sign).count();
            lines.clone().map(width).filter(|width| *width > 0)
        };
        Ok(Dividers {
            widths: wide(b'=').collect(),
            marks: wide(b'<').collect(),
        })
    }

    async fn commit(
        &self,
        project: &Path,
        tree: &str,
        parents: &[&str],
        message: &str,
    ) -> Result<String, AwayError> {
        let mut args = self.signed(project).await?;
        args.extend(["commit-tree", tree, "-m", message]);
        for parent in parents {
            args.extend(["-p", parent]);
        }
        let args = args.into_iter().map(Into::into).collect();
        self.run(project, None, args).await
    }

    async fn move_branch(
        &self,
        project: &Path,
        branch: &str,
        from: &str,
        to: &str,
    ) -> Result<Moved, AwayError> {
        let is_out_here = self.branch_there(project).await?.as_deref() == Some(branch);
        if self.tip(project, branch).await?.as_deref() != Some(from) {
            return Ok(Moved::NoLongerFrom);
        }
        if self.is_at_work(project).await? {
            return Ok(Moved::GitAtWork);
        }
        if self.is_out_elsewhere(project, branch).await? {
            return Ok(Moved::OutElsewhere);
        }
        let said = if is_out_here {
            let forward = [
                "merge",
                "--quiet",
                "--ff-only",
                "--no-squash",
                "--no-autostash",
                "--no-verify-signatures",
                "--no-overwrite-ignore",
                to,
            ];
            self.moves(project, branch, &forward).await?
        } else {
            let to_branch = format!("{to}:refs/heads/{branch}");
            let forward = [
                "fetch",
                "--quiet",
                "--no-write-fetch-head",
                "--no-prune",
                "--no-tags",
                "--no-recurse-submodules",
                ".",
                &to_branch,
            ];
            self.moves(project, branch, &forward).await?
        };
        self.what_became(project, branch, (from, to), &said).await
    }
}
