use crate::reader::{trimmed, Git};
use nessa_changes::application::{BaseFacts, ComparedWith, RepositoryRoot, SourceError};
use nessa_changes::domain::ObjectId;

const BASE_REFS: [&str; 5] = [
    "refs/remotes/origin/HEAD",
    "refs/remotes/origin/main",
    "refs/remotes/origin/master",
    "refs/heads/main",
    "refs/heads/master",
];

impl Git {
    pub(crate) fn base_now(
        &self,
        repository: &RepositoryRoot,
        with: Option<&ComparedWith>,
    ) -> Result<BaseFacts, SourceError> {
        let root = repository.root.as_path();
        let format = Some(repository.format);
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        let branch = self.current_branch(root, format)?;
        let github = self.github_now(root, branch.as_deref());
        if let Some(with) = with {
            return Ok(BaseFacts {
                name,
                branch,
                base_ref: Some(with.branch.clone()),
                base_commit: Some(with.base.clone()),
                github,
            });
        }
        let head = self.commit(root, format, "HEAD")?;
        let mut base = None;
        if head.is_some() {
            for name in BASE_REFS {
                if self.commit(root, format, name)?.is_some() {
                    base = Some(name);
                    break;
                }
            }
        }
        let Some(base_ref) = base else {
            return Ok(BaseFacts {
                name,
                branch,
                base_ref: None,
                base_commit: None,
                github,
            });
        };
        let merge = self.run(root, format, &["merge-base", "HEAD", base_ref])?;
        let base_commit = merge
            .success
            .then(|| ObjectId::parse(trimmed(&merge.stdout)))
            .flatten();
        let shown = self.run(root, format, &["rev-parse", "--abbrev-ref", base_ref])?;
        let base_ref = shown
            .success
            .then(|| trimmed(&shown.stdout).to_owned())
            .filter(|shown| !shown.is_empty())
            .unwrap_or_else(|| base_ref.to_owned());
        Ok(BaseFacts {
            name,
            branch,
            base_ref: base_commit.as_ref().map(|_| base_ref),
            base_commit,
            github,
        })
    }
}
