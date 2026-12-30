use crate::reader::{trimmed, Git};
use nessa_changes::application::SourceError;
use nessa_changes::domain::{github_repository, ObjectFormat};
use std::path::Path;

const MAX_GITHUB_NAME_BYTES: usize = 256;

impl Git {
    pub(crate) fn current_branch(
        &self,
        folder: &Path,
        format: Option<ObjectFormat>,
    ) -> Result<Option<String>, SourceError> {
        let ran = self.run(folder, format, &["symbolic-ref", "-q", "HEAD"])?;
        Ok(trimmed(&ran.stdout)
            .strip_prefix("refs/heads/")
            .filter(|_| ran.success)
            .map(str::to_owned))
    }

    pub(crate) fn github_now(&self, folder: &Path, branch: Option<&str>) -> Option<String> {
        self.remotes_now(folder, branch)
            .unwrap_or_default()
            .iter()
            .find_map(|address| github_repository(address))
            .filter(|repository| repository.len() <= MAX_GITHUB_NAME_BYTES)
    }

    pub(crate) fn remotes_now(
        &self,
        folder: &Path,
        branch: Option<&str>,
    ) -> Result<Vec<String>, SourceError> {
        let of_branch = match branch {
            Some(branch) => {
                let key = format!("branch.{branch}.remote");
                let ran = self.run(folder, None, &["config", "--get", &key])?;
                ran.success.then(|| trimmed(&ran.stdout).to_owned())
            }
            None => None,
        };
        let ran = self.run(folder, None, &["remote", "-v"])?;
        if !ran.success {
            return Err(SourceError::GitFailed("git remote failed".to_owned()));
        }
        let told = String::from_utf8_lossy(&ran.stdout);
        let mut remotes: Vec<(&str, &str)> = told
            .lines()
            .filter_map(|line| line.rsplit_once(" (fetch)")?.0.split_once('\t'))
            .collect();
        remotes.sort_by_key(|(name, _)| match *name {
            name if of_branch.as_deref() == Some(name) => 0,
            "origin" => 1,
            _ => 2,
        });
        Ok(remotes
            .into_iter()
            .map(|(_, address)| address.to_owned())
            .collect())
    }
}
