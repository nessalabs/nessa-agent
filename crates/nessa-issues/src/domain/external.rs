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

/// A GitHub issue or pull request: `owner/repository#number`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GithubIssueRef {
    owner: String,
    repository: String,
    number: u64,
}

impl GithubIssueRef {
    pub fn new(owner: &str, repository: &str, number: u64) -> Result<Self, ValueError> {
        let owner_ok = (1..=39).contains(&owner.len())
            && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !owner.starts_with('-');
        let repository_ok = (1..=100).contains(&repository.len())
            && repository
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && repository != "."
            && repository != "..";
        if !owner_ok || !repository_ok || number == 0 {
            return Err(ValueError::Malformed);
        }
        Ok(Self {
            owner: owner.to_owned(),
            repository: repository.to_owned(),
            number,
        })
    }

    /// Reads `owner/repository#number`.
    pub fn parse(value: &str) -> Result<Self, ValueError> {
        let (path, number) = value.split_once('#').ok_or(ValueError::Malformed)?;
        let (owner, repository) = path.split_once('/').ok_or(ValueError::Malformed)?;
        let number = number.parse::<u64>().map_err(|_| ValueError::Malformed)?;
        Self::new(owner, repository, number)
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn repository(&self) -> &str {
        &self.repository
    }

    pub fn number(&self) -> u64 {
        self.number
    }
}

impl fmt::Display for GithubIssueRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}#{}", self.owner, self.repository, self.number)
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
}
