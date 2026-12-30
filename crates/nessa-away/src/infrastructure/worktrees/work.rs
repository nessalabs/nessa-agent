use super::{git_failed, has_repository_inside, refused, words, GitWorktrees};
use crate::{
    application::{CarriesWork, Combined, HeldWork, Merge, Moved, Worktrees},
    domain::AwayError,
};
use async_trait::async_trait;
use std::path::Path;

const NESSA_MADE_IT: [&str; 4] = ["-c", "user.name=Nessa", "-c", "user.email=nessa@localhost"];

const QUIETLY: [&str; 6] = [
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
    "-c",
    "protocol.version=2",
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

    async fn moves(&self, project: &Path, args: &[&str]) -> Result<Option<String>, AwayError> {
        let ran = self.git(project).args(QUIETLY).args(args).output().await;
        let ran = ran.map_err(git_failed)?;
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        Ok((!ran.status.success()).then_some(said))
    }

    async fn why_it_stays(
        &self,
        project: &Path,
        branch: &str,
        (from, to): (&str, &str),
        said: &str,
    ) -> Result<Moved, AwayError> {
        let tip = self.tip(project, branch).await?;
        match tip.as_deref() {
            Some(tip) if tip == from => {}
            Some(tip) if self.has_commit(project, tip, to).await? => return Ok(Moved::There),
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
        if let Some(work) = self.git_at_work(folder).await? {
            return Ok(Some(work));
        }
        let place = folder.to_owned();
        let looked = tokio::task::spawn_blocking(move || has_repository_inside(&place))
            .await
            .map_err(git_failed)?;
        match looked {
            Ok(false) => {}
            Ok(true) => return Ok(Some(HeldWork::OtherRepository)),
            Err(error) => {
                tracing::warn!(%error, "a part of a chat's own copy can't be read");
                return Ok(Some(HeldWork::NotWhole));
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

    async fn save_open_changes(&self, folder: &Path, message: &str) -> Result<(), AwayError> {
        self.run(folder, None, words(["add", "--all", "--", ":/"]))
            .await?;
        let is_the_same = ["diff", "--cached", "--quiet", "HEAD"];
        if self.answers(folder, &is_the_same).await?.is_some() {
            return Ok(());
        }
        let commit = ["commit", "--quiet", "--no-verify", "--no-gpg-sign", "-m"];
        let ran = self
            .git(folder)
            .args(QUIETLY)
            .args(self.signed(folder).await?)
            .args(commit)
            .arg(message)
            .output()
            .await
            .map_err(git_failed)?;
        if !ran.status.success() {
            return Err(refused(&ran.stderr));
        }
        Ok(())
    }

    async fn head(&self, folder: &Path) -> Result<String, AwayError> {
        self.run(folder, None, words(["rev-parse", "--verify", "HEAD"]))
            .await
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

    async fn combine(&self, project: &Path, merge: Merge<'_>) -> Result<Combined, AwayError> {
        let mut command = self.git(project);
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
            (Some(1), Some(_)) => Ok(Combined::Conflict(said.map(str::to_owned).collect())),
            _ => Err(refused(&ran.stderr)),
        }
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
        let stays = if is_out_here {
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
            self.moves(project, &forward).await?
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
            self.moves(project, &forward).await?
        };
        match stays {
            None => Ok(Moved::There),
            Some(said) => self.why_it_stays(project, branch, (from, to), &said).await,
        }
    }
}
