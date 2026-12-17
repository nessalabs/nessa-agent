use super::ValueError;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalSource {
    Github,
    /// An MCP issue provider. Only its sync makes these: a person cannot
    /// link an issue to one.
    Provider,
}

impl ExternalSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Provider => "provider",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "github" => Some(Self::Github),
            "provider" => Some(Self::Provider),
            _ => None,
        }
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GithubIssueRef {
    repo: GithubRepo,
    number: u64,
}

impl GithubIssueRef {
    pub fn new(owner: &str, repository: &str, number: u64) -> Result<Self, ValueError> {
        GithubRepo::new(owner, repository)?.issue(number)
    }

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

/// How a provider mirror names its item: the item's address, cut to the
/// 256 bytes an issue reference holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProviderItemRef(String);

impl ProviderItemRef {
    pub const MAX_BYTES: usize = 256;

    pub fn new(item: &str) -> Result<Self, ValueError> {
        let mut end = item.len().min(Self::MAX_BYTES);
        while !item.is_char_boundary(end) {
            end -= 1;
        }
        let cut = &item[..end];
        if cut.is_empty() {
            return Err(ValueError::Malformed);
        }
        Ok(Self(cut.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExternalIssue {
    Github(GithubIssueRef),
    Provider(ProviderItemRef),
}

impl ExternalIssue {
    /// A reference a person gave: only a tracker a person may link to.
    pub fn parse(source: &str, reference: &str) -> Result<Self, ValueError> {
        match ExternalSource::parse(source).ok_or(ValueError::Malformed)? {
            ExternalSource::Github => GithubIssueRef::parse(reference).map(Self::Github),
            ExternalSource::Provider => Err(ValueError::Malformed),
        }
    }

    /// A reference as the store keeps it, a provider mirror's too.
    pub fn stored(source: &str, reference: &str) -> Result<Self, ValueError> {
        match ExternalSource::parse(source).ok_or(ValueError::Malformed)? {
            ExternalSource::Provider => ProviderItemRef::new(reference).map(Self::Provider),
            ExternalSource::Github => Self::parse(source, reference),
        }
    }

    pub fn source(&self) -> ExternalSource {
        match self {
            Self::Github(_) => ExternalSource::Github,
            Self::Provider(_) => ExternalSource::Provider,
        }
    }

    pub fn reference(&self) -> String {
        match self {
            Self::Github(reference) => reference.to_string(),
            Self::Provider(item) => item.as_str().to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExternalProject {
    Github(GithubRepo),
}

impl ExternalProject {
    pub fn parse(source: &str, reference: &str) -> Result<Self, ValueError> {
        match ExternalSource::parse(source).ok_or(ValueError::Malformed)? {
            ExternalSource::Github => GithubRepo::parse(reference).map(Self::Github),
            ExternalSource::Provider => Err(ValueError::Malformed),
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

    pub fn holds(&self, issue: &ExternalIssue) -> bool {
        match (self, issue) {
            (Self::Github(repo), ExternalIssue::Github(reference)) => reference.repo() == repo,
            (Self::Github(_), ExternalIssue::Provider(_)) => false,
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
    fn a_person_cannot_link_to_a_provider_item_but_the_store_reads_one_back_cut() {
        assert!(ExternalIssue::parse("provider", "item-1").is_err());
        let long = format!("{}é", "x".repeat(255));
        let stored = ExternalIssue::stored("provider", &long).unwrap();
        assert_eq!(stored.source(), ExternalSource::Provider);
        assert_eq!(stored.reference(), "x".repeat(255));
        assert!(ExternalIssue::stored("provider", "").is_err());
        assert!(ExternalProject::parse("provider", "scope").is_err());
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
