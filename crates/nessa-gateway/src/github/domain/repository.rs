//! The repository and read operation an agent may ask the gateway to perform.
//! No caller-supplied URL or path is retained.

/// One repository on github.com, named by its owner and name, or by
/// GitHub's numeric id, which stays the same when it is renamed or moved.
/// Its parts are safe URL path segments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubRepository {
    address: Address,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Address {
    Named { owner: Box<str>, name: Box<str> },
    Id(u64),
}

/// A read of the signed-in person's own GitHub, not of one repository: the
/// app's installations they can reach, and each one's repositories, for
/// choosing a project's issue source (nessa-agent#1540).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubUserRead {
    /// `user/installations`, the first hundred.
    Installations,
    /// One page of an installation's repositories, a hundred to a page.
    InstallationRepositories { installation: u64, page: u32 },
}

impl GithubUserRead {
    /// The most an answer may hold, in bytes.
    pub const ANSWER_LIMIT: usize = 4 * 1024 * 1024;

    /// The path beneath the API host.
    pub fn path(self) -> String {
        match self {
            Self::Installations => "user/installations?per_page=100".to_owned(),
            Self::InstallationRepositories { installation, page } => format!(
                "user/installations/{installation}/repositories?per_page=100&page={}",
                page.max(1)
            ),
        }
    }
}

/// The read the broker performs within one repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadKind {
    /// Repository metadata.
    Repository,
    /// One issue by number.
    Issue(u64),
    /// One pull request by number.
    PullRequest(u64),
    /// One page of the repository's issues, open and closed, changed at or
    /// after `since` (Unix seconds; from the start when `None`), the oldest
    /// created first, an order a change never moves, for a project that
    /// takes its issues from it (nessa-agent#1540). GitHub lists pull
    /// requests among them. A page holds [`GithubReadKind::MIN_PER_PAGE`] to
    /// [`GithubReadKind::ISSUES_PER_PAGE`], and starts before the
    /// [`GithubReadKind::MAX_ISSUE_ENTRIES`]th entry.
    IssuesSince {
        since: Option<i64>,
        page: u32,
        per_page: u32,
    },
    /// One page of a hundred events on one issue's timeline, oldest first,
    /// for the pull requests that cross-reference it. `page` runs from 1 to
    /// [`GithubReadKind::MAX_LIST_PAGES`].
    IssueTimeline {
        number: u64,
        page: u32,
    },
    /// One page of a hundred check runs on one commit. `page` runs from 1
    /// to [`GithubReadKind::MAX_LIST_PAGES`].
    CheckRuns {
        sha: CommitSha,
        page: u32,
    },
    CombinedStatus {
        sha: CommitSha,
    },
    /// One page of a hundred reviews of one pull request, oldest first.
    /// `page` runs from 1 to [`GithubReadKind::MAX_LIST_PAGES`].
    PullReviews {
        number: u64,
        page: u32,
    },
    RecentIssues {
        per_page: u32,
    },
    RecentPulls {
        per_page: u32,
    },
    IssueComments {
        number: u64,
        page: u32,
    },
    PullFiles {
        number: u64,
        page: u32,
    },
    CompareCommits {
        base: CommitSha,
        head: CommitSha,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubWriteKind {
    IssueComment { number: u64 },
    CommentReaction { comment_id: u64 },
}

/// A full commit id: forty lowercase hexadecimal characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitSha([u8; 40]);

impl CommitSha {
    pub fn parse(value: &str) -> Option<Self> {
        let bytes: [u8; 40] = value.as_bytes().try_into().ok()?;
        bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
            .then_some(Self(bytes))
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }
}

impl GithubReadKind {
    /// Issues a page holds, unless one that large was too big to read.
    pub const ISSUES_PER_PAGE: u32 = 50;
    /// The fewest a smaller page is cut down to.
    pub const MIN_PER_PAGE: u32 = 5;
    /// How far into one listing a page may start, in entries, whatever the
    /// page size: a smaller page never reaches less far.
    pub const MAX_ISSUE_ENTRIES: u32 = 100_000;
    /// Entries one page of a timeline or of reviews holds.
    pub const LIST_PER_PAGE: usize = 100;
    /// How many pages of one timeline or one pull's reviews are read.
    pub const MAX_LIST_PAGES: u32 = 10;

    /// The most an answer to this read may hold, in bytes. A GitHub issue
    /// body runs to about 256 KB, so one issue may be large.
    pub fn answer_limit(self) -> usize {
        match self {
            Self::IssuesSince { .. }
            | Self::IssueTimeline { .. }
            | Self::CheckRuns { .. }
            | Self::RecentIssues { .. }
            | Self::RecentPulls { .. }
            | Self::IssueComments { .. }
            | Self::PullFiles { .. }
            | Self::CompareCommits { .. } => 4 * 1024 * 1024,
            Self::Issue(_)
            | Self::PullRequest(_)
            | Self::PullReviews { .. }
            | Self::CombinedStatus { .. } => 1024 * 1024,
            _ => 64 * 1024,
        }
    }
}

/// Why an agent's repository read arguments were refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadInputError {
    /// The owner or repository name is not a GitHub path segment this broker accepts.
    Repository,
    /// An issue or pull request number must be positive.
    Number,
}

impl GithubRepository {
    /// Construct from two caller-supplied names, before any token or network access.
    pub fn new(owner: &str, name: &str) -> Result<Self, GithubReadInputError> {
        let owner_ok = !owner.is_empty()
            && owner.len() <= 39
            && owner
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        let name_ok = !name.is_empty()
            && name.len() <= 100
            && name != "."
            && name != ".."
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
        if !owner_ok || !name_ok {
            return Err(GithubReadInputError::Repository);
        }
        Ok(Self {
            address: Address::Named {
                owner: owner.into(),
                name: name.into(),
            },
        })
    }

    /// The repository GitHub numbers `id`, whatever it is called now.
    pub fn by_id(id: u64) -> Result<Self, GithubReadInputError> {
        if id == 0 {
            return Err(GithubReadInputError::Repository);
        }
        Ok(Self {
            address: Address::Id(id),
        })
    }

    /// Owner name, preserved as given; `None` for a repository named by id.
    pub fn owner(&self) -> Option<&str> {
        match &self.address {
            Address::Named { owner, .. } => Some(owner),
            Address::Id(_) => None,
        }
    }

    /// Repository name, preserved as given; `None` for a repository named by id.
    pub fn name(&self) -> Option<&str> {
        match &self.address {
            Address::Named { name, .. } => Some(name),
            Address::Id(_) => None,
        }
    }

    /// Path beneath the gateway's configured GitHub API base. Only the
    /// constructors' path segments can reach this method.
    pub fn path(&self, kind: GithubReadKind) -> Result<String, GithubReadInputError> {
        let root = match &self.address {
            Address::Named { owner, name } => format!("repos/{owner}/{name}"),
            Address::Id(id) => format!("repositories/{id}"),
        };
        Ok(match kind {
            GithubReadKind::Repository => root,
            GithubReadKind::Issue(number) if number > 0 => format!("{root}/issues/{number}"),
            GithubReadKind::PullRequest(number) if number > 0 => {
                format!("{root}/pulls/{number}")
            }
            GithubReadKind::IssuesSince {
                since,
                page,
                per_page,
            } if page >= 1
                && (GithubReadKind::MIN_PER_PAGE..=GithubReadKind::ISSUES_PER_PAGE)
                    .contains(&per_page)
                && (page - 1).saturating_mul(per_page) < GithubReadKind::MAX_ISSUE_ENTRIES =>
            {
                let since = match since {
                    None => String::new(),
                    Some(seconds) => {
                        format!(
                            "&since={}",
                            rfc3339(seconds).ok_or(GithubReadInputError::Number)?
                        )
                    }
                };
                format!(
                    "{root}/issues?state=all&sort=created&direction=asc&per_page={per_page}&page={page}{since}"
                )
            }
            GithubReadKind::IssueTimeline { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/issues/{number}/timeline?per_page=100&page={page}")
            }
            GithubReadKind::CheckRuns { sha, page }
                if (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!(
                    "{root}/commits/{}/check-runs?per_page=100&page={page}",
                    sha.as_str()
                )
            }
            GithubReadKind::PullReviews { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/pulls/{number}/reviews?per_page=100&page={page}")
            }
            GithubReadKind::CombinedStatus { sha } => {
                format!("{root}/commits/{}/status?per_page=100", sha.as_str())
            }
            GithubReadKind::RecentIssues { per_page }
                if (GithubReadKind::MIN_PER_PAGE..=GithubReadKind::ISSUES_PER_PAGE)
                    .contains(&per_page) =>
            {
                format!("{root}/issues?state=all&sort=updated&direction=desc&per_page={per_page}")
            }
            GithubReadKind::RecentPulls { per_page }
                if (GithubReadKind::MIN_PER_PAGE..=GithubReadKind::ISSUES_PER_PAGE)
                    .contains(&per_page) =>
            {
                format!("{root}/pulls?state=all&sort=updated&direction=desc&per_page={per_page}")
            }
            GithubReadKind::IssueComments { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/issues/{number}/comments?per_page=100&page={page}")
            }
            GithubReadKind::PullFiles { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/pulls/{number}/files?per_page=100&page={page}")
            }
            GithubReadKind::CompareCommits { base, head } => {
                format!(
                    "{root}/compare/{}...{}?per_page=1",
                    base.as_str(),
                    head.as_str()
                )
            }
            _ => return Err(GithubReadInputError::Number),
        })
    }

    pub fn write_path(&self, kind: GithubWriteKind) -> Result<String, GithubReadInputError> {
        let root = match &self.address {
            Address::Named { owner, name } => format!("repos/{owner}/{name}"),
            Address::Id(id) => format!("repositories/{id}"),
        };
        Ok(match kind {
            GithubWriteKind::IssueComment { number } if number > 0 => {
                format!("{root}/issues/{number}/comments")
            }
            GithubWriteKind::CommentReaction { comment_id } if comment_id > 0 => {
                format!("{root}/issues/comments/{comment_id}/reactions")
            }
            _ => return Err(GithubReadInputError::Number),
        })
    }

    pub fn content_path(
        &self,
        file_path: &str,
        sha: CommitSha,
    ) -> Result<String, GithubReadInputError> {
        if file_path.is_empty() || file_path.len() > 1024 || file_path.starts_with('/') {
            return Err(GithubReadInputError::Repository);
        }
        let mut encoded = Vec::new();
        for segment in file_path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(GithubReadInputError::Repository);
            }
            let part = percent_encode_segment(segment);
            encoded.push(part);
        }
        let root = match &self.address {
            Address::Named { owner, name } => format!("repos/{owner}/{name}"),
            Address::Id(id) => format!("repositories/{id}"),
        };
        Ok(format!(
            "{root}/contents/{}?ref={}",
            encoded.join("/"),
            sha.as_str()
        ))
    }
}

fn percent_encode_segment(segment: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(segment.len());
    for &byte in segment.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

/// `seconds` since the Unix epoch as GitHub's ISO 8601 UTC form,
/// `2026-11-29T22:11:29Z`; `None` before 1970 or past the year 9999.
pub fn rfc3339(seconds: i64) -> Option<String> {
    if !(0..=253_402_300_799).contains(&seconds) {
        return None;
    }
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    ))
}

/// GitHub's ISO 8601 UTC time (`2026-11-29T22:11:29Z`) as seconds since
/// the Unix epoch. Any other form is `None`.
pub fn parse_rfc3339(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = value.get(range)?;
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second;
    (rfc3339(seconds).as_deref() == Some(value) || second == 60).then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_paths_have_only_fixed_segments_and_positive_numbers() {
        let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        assert_eq!(
            repo.path(GithubReadKind::Repository).unwrap(),
            "repos/nessalabs/nessa-agent"
        );
        assert_eq!(
            repo.path(GithubReadKind::Issue(7)).unwrap(),
            "repos/nessalabs/nessa-agent/issues/7"
        );
        assert_eq!(
            repo.path(GithubReadKind::PullRequest(9)).unwrap(),
            "repos/nessalabs/nessa-agent/pulls/9"
        );
        assert_eq!(
            repo.path(GithubReadKind::Issue(0)),
            Err(GithubReadInputError::Number)
        );
        assert_eq!(
            repo.path(GithubReadKind::IssueTimeline { number: 7, page: 1 })
                .unwrap(),
            "repos/nessalabs/nessa-agent/issues/7/timeline?per_page=100&page=1"
        );
        assert_eq!(
            repo.path(GithubReadKind::PullReviews {
                number: 9,
                page: 10
            })
            .unwrap(),
            "repos/nessalabs/nessa-agent/pulls/9/reviews?per_page=100&page=10"
        );
        let sha = CommitSha::parse("0123456789abcdef0123456789abcdef01234567").unwrap();
        assert_eq!(
            repo.path(GithubReadKind::CheckRuns { sha, page: 2 }).unwrap(),
            "repos/nessalabs/nessa-agent/commits/0123456789abcdef0123456789abcdef01234567/check-runs?per_page=100&page=2"
        );
        assert_eq!(
            repo.path(GithubReadKind::CombinedStatus { sha }).unwrap(),
            "repos/nessalabs/nessa-agent/commits/0123456789abcdef0123456789abcdef01234567/status?per_page=100"
        );
        assert_eq!(
            repo.path(GithubReadKind::CheckRuns { sha, page: 0 }),
            Err(GithubReadInputError::Number)
        );
        for refused in [
            "",
            "0123456789ABCDEF0123456789abcdef01234567",
            "0123456789abcdef0123456789abcdef0123456",
            "0123456789abcdef0123456789abcdef01234567/",
            "../456789abcdef0123456789abcdef0123456789",
        ] {
            assert_eq!(CommitSha::parse(refused), None, "{refused}");
        }
        for kind in [
            GithubReadKind::IssueTimeline { number: 0, page: 1 },
            GithubReadKind::IssueTimeline { number: 7, page: 0 },
            GithubReadKind::PullReviews { number: 0, page: 1 },
            GithubReadKind::PullReviews {
                number: 9,
                page: 11,
            },
        ] {
            assert_eq!(repo.path(kind), Err(GithubReadInputError::Number));
        }
        let since = |since, page, per_page| GithubReadKind::IssuesSince {
            since,
            page,
            per_page,
        };
        assert_eq!(
            repo.path(since(None, 2, 50)).unwrap(),
            "repos/nessalabs/nessa-agent/issues?state=all&sort=created&direction=asc&per_page=50&page=2"
        );
        let by_id = GithubRepository::by_id(7_000_123).unwrap();
        assert_eq!(by_id.owner(), None);
        assert_eq!(
            by_id.path(since(Some(1_764_454_289), 1, 25)).unwrap(),
            "repositories/7000123/issues?state=all&sort=created&direction=asc&per_page=25&page=1&since=2025-11-29T22:11:29Z"
        );
        assert_eq!(
            by_id.path(GithubReadKind::Issue(3)).unwrap(),
            "repositories/7000123/issues/3"
        );
        assert_eq!(
            GithubRepository::by_id(0),
            Err(GithubReadInputError::Repository)
        );
        assert!(repo
            .path(since(None, GithubReadKind::MAX_ISSUE_ENTRIES / 5, 5))
            .is_ok());
        for kind in [
            since(None, 0, 50),
            since(None, GithubReadKind::MAX_ISSUE_ENTRIES / 50 + 1, 50),
            since(None, GithubReadKind::MAX_ISSUE_ENTRIES / 5 + 1, 5),
            since(None, 1, 4),
            since(None, 1, 51),
            since(Some(-1), 1, 50),
        ] {
            assert_eq!(repo.path(kind), Err(GithubReadInputError::Number));
        }
        for (owner, name) in [
            ("", "repo"),
            ("a/b", "repo"),
            ("owner", ".."),
            ("owner", "repo/other"),
            ("owner", "repo?token=1"),
            ("owner", "%2e%2e"),
            ("owner", "repo\n"),
        ] {
            assert_eq!(
                GithubRepository::new(owner, name),
                Err(GithubReadInputError::Repository)
            );
        }
    }

    #[test]
    fn github_times_read_back_as_written() {
        for (text, seconds) in [
            ("1970-01-01T00:00:00Z", 0),
            ("2000-02-29T12:00:00Z", 951_825_600),
            ("2025-11-29T22:11:29Z", 1_764_454_289),
            ("2026-03-01T00:00:00Z", 1_772_323_200),
        ] {
            assert_eq!(parse_rfc3339(text), Some(seconds), "{text}");
            assert_eq!(rfc3339(seconds).as_deref(), Some(text));
        }
        for refused in [
            "2026-02-30T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-11-29 22:11:29Z",
            "2026-11-29T22:11:29+01:00",
            "2026-11-29T22:11:29.5Z",
            "+026-11-29T22:11:29Z",
            "",
        ] {
            assert_eq!(parse_rfc3339(refused), None, "{refused}");
        }
    }

    #[test]
    fn content_path_uses_rfc3986_path_segment_encoding() {
        let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        let sha = CommitSha::parse("0123456789abcdef0123456789abcdef01234567").unwrap();
        assert_eq!(
            repo.content_path("docs/my file+1.md", sha).unwrap(),
            "repos/nessalabs/nessa-agent/contents/docs/my%20file%2B1.md?ref=0123456789abcdef0123456789abcdef01234567"
        );
    }
}
