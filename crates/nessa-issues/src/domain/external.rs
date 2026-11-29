//! Issues that live in another tracker. Nessa keeps only a link to them: a
//! source and the tracker's own reference. GitHub is the only source today;
//! another tracker is another variant here and another adapter behind
//! [`crate::application::ExternalIssues`].
use super::ValueError;
use std::fmt;

/// Which tracker an outside issue is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalSource {
    Github,
}

impl ExternalSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "github" => Some(Self::Github),
            _ => None,
        }
    }
}

/// A GitHub repository: `owner/repository`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GithubRepo {
    owner: String,
    repository: String,
}

impl GithubRepo {
    pub fn new(owner: &str, repository: &str) -> Result<Self, ValueError> {
        let owner_ok = (1..=39).contains(&owner.len())
            && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !owner.starts_with('-');
        let repository_ok = (1..=100).contains(&repository.len())
            && repository
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && repository != "."
            && repository != "..";
        if !owner_ok || !repository_ok {
            return Err(ValueError::Malformed);
        }
        Ok(Self {
            owner: owner.to_owned(),
            repository: repository.to_owned(),
        })
    }

    /// Reads `owner/repository`.
    pub fn parse(value: &str) -> Result<Self, ValueError> {
        let (owner, repository) = value.split_once('/').ok_or(ValueError::Malformed)?;
        Self::new(owner, repository)
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// Issue `number` in this repository.
    pub fn issue(&self, number: u64) -> Result<GithubIssueRef, ValueError> {
        if number == 0 {
            return Err(ValueError::Malformed);
        }
        Ok(GithubIssueRef {
            repo: self.clone(),
            number,
        })
    }
}

impl fmt::Display for GithubRepo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.repository)
    }
}

/// A GitHub issue or pull request: `owner/repository#number`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GithubIssueRef {
    repo: GithubRepo,
    number: u64,
}

impl GithubIssueRef {
    pub fn new(owner: &str, repository: &str, number: u64) -> Result<Self, ValueError> {
        GithubRepo::new(owner, repository)?.issue(number)
    }

    /// Reads `owner/repository#number`.
    pub fn parse(value: &str) -> Result<Self, ValueError> {
        let (path, number) = value.split_once('#').ok_or(ValueError::Malformed)?;
        let number = number.parse::<u64>().map_err(|_| ValueError::Malformed)?;
        GithubRepo::parse(path)?.issue(number)
    }

    pub fn repo(&self) -> &GithubRepo {
        &self.repo
    }

    pub fn owner(&self) -> &str {
        self.repo.owner()
    }

    pub fn repository(&self) -> &str {
        self.repo.repository()
    }

    pub fn number(&self) -> u64 {
        self.number
    }
}

impl fmt::Display for GithubIssueRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.repo, self.number)
    }
}

/// One outside issue linked to a Nessa issue.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExternalIssue {
    Github(GithubIssueRef),
}

impl ExternalIssue {
    /// Reads a source and its reference, as the methods and the store carry them.
    pub fn parse(source: &str, reference: &str) -> Result<Self, ValueError> {
        match ExternalSource::parse(source).ok_or(ValueError::Malformed)? {
            ExternalSource::Github => GithubIssueRef::parse(reference).map(Self::Github),
        }
    }

    pub fn source(&self) -> ExternalSource {
        match self {
            Self::Github(_) => ExternalSource::Github,
        }
    }

    pub fn reference(&self) -> String {
        match self {
            Self::Github(reference) => reference.to_string(),
        }
    }
}

/// A project in another tracker that a Nessa project takes its issues from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExternalProject {
    Github(GithubRepo),
}

impl ExternalProject {
    /// Reads a source and its project reference (`owner/repository` for GitHub).
    pub fn parse(source: &str, reference: &str) -> Result<Self, ValueError> {
        match ExternalSource::parse(source).ok_or(ValueError::Malformed)? {
            ExternalSource::Github => GithubRepo::parse(reference).map(Self::Github),
        }
    }

    pub fn source(&self) -> ExternalSource {
        match self {
            Self::Github(_) => ExternalSource::Github,
        }
    }

    pub fn reference(&self) -> String {
        match self {
            Self::Github(repo) => repo.to_string(),
        }
    }

    /// Whether `issue` is one of this project's.
    pub fn holds(&self, issue: &ExternalIssue) -> bool {
        match (self, issue) {
            (Self::Github(repo), ExternalIssue::Github(reference)) => reference.repo() == repo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_reference_reads_back_as_written() {
        let link = ExternalIssue::parse("github", "nessalabs/nessa-agent#1540").unwrap();
        assert_eq!(link.source(), ExternalSource::Github);
        assert_eq!(link.reference(), "nessalabs/nessa-agent#1540");
    }

    #[test]
    fn malformed_references_and_unknown_sources_are_refused() {
        for reference in [
            "nessa-agent#1",
            "a/b",
            "a/b#0",
            "a/b#x",
            "-a/b#1",
            "a/../b#1",
            "a/..#1",
        ] {
            assert!(
                ExternalIssue::parse("github", reference).is_err(),
                "{reference}"
            );
        }
        assert!(ExternalIssue::parse("linear", "TEAM-1").is_err());
    }

    #[test]
    fn a_github_project_holds_only_its_own_repositorys_issues() {
        let project = ExternalProject::parse("github", "nessalabs/nessa-agent").unwrap();
        assert_eq!(project.reference(), "nessalabs/nessa-agent");
        let own = ExternalIssue::parse("github", "nessalabs/nessa-agent#7").unwrap();
        let other = ExternalIssue::parse("github", "nessalabs/nessa_ui#7").unwrap();
        assert!(project.holds(&own));
        assert!(!project.holds(&other));
        for refused in ["nessalabs", "nessalabs/", "/x", "a/b/c", "-a/b"] {
            assert!(
                ExternalProject::parse("github", refused).is_err(),
                "{refused}"
            );
        }
    }
}
