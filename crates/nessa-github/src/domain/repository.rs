#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubRepository {
    address: Address,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Address {
    Named { owner: Box<str>, name: Box<str> },
    Id(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubUserRead {
    Installations,
    InstallationRepositories { installation: u64, page: u32 },
}

impl GithubUserRead {
    pub const ANSWER_LIMIT: usize = 4 * 1024 * 1024;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadKind {
    Repository,
    Issue(u64),
    PullRequest(u64),
    IssuesSince {
        since: Option<i64>,
        page: u32,
        per_page: u32,
    },
    IssueTimeline {
        number: u64,
        page: u32,
    },
    CheckRuns {
        sha: CommitSha,
        page: u32,
    },
    CombinedStatus {
        sha: CommitSha,
    },
    PullReviews {
        number: u64,
        page: u32,
    },
    PullComments {
        number: u64,
        page: u32,
    },
    PullFiles {
        number: u64,
        page: u32,
    },
    Issues {
        state: GithubListedState,
        page: u32,
        per_page: u32,
    },
    Pulls {
        state: GithubListedState,
        per_page: u32,
    },
    PullsOfBranch {
        branch: BranchName,
    },
    OpenPullsOfBranch {
        branch: BranchName,
    },
    IssueComments {
        number: u64,
        page: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubListedState {
    Open,
    Closed,
}

impl GithubListedState {
    fn query(self) -> &'static str {
        match self {
            Self::Open => "state=open&sort=created&direction=desc",
            Self::Closed => "state=closed&sort=updated&direction=desc",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubWriteKind {
    IssueComment { number: u64 },
    CommentReaction { comment_id: u64 },
    DeleteCommentReaction { comment_id: u64, reaction_id: u64 },
    PullMerge { number: u64 },
    Issue,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct BranchName {
    bytes: [u8; Self::MAX_BYTES],
    len: u8,
}

impl BranchName {
    pub const MAX_BYTES: usize = 200;

    pub fn parse(value: &str) -> Option<Self> {
        if value.is_empty() || value.chars().any(char::is_control) {
            return None;
        }
        let mut bytes = [0; Self::MAX_BYTES];
        bytes
            .get_mut(..value.len())?
            .copy_from_slice(value.as_bytes());
        let len = u8::try_from(value.len()).ok()?;
        Some(Self { bytes, len })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }

    fn query(&self) -> String {
        self.as_str()
            .bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(byte).to_string()
                }
                _ => format!("%{byte:02X}"),
            })
            .collect()
    }
}

impl std::fmt::Debug for BranchName {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "BranchName({:?})", self.as_str())
    }
}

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
    pub const ISSUES_PER_PAGE: u32 = 50;
    pub const MIN_PER_PAGE: u32 = 5;
    pub const MAX_ISSUE_ENTRIES: u32 = 100_000;
    pub const LIST_PER_PAGE: usize = 100;
    pub const MAX_LIST_PAGES: u32 = 10;
    pub const PULL_FILES_PER_PAGE: u32 = 30;
    pub const MAX_PULL_FILES: u32 = 3000;
    pub const PULLS_OF_A_BRANCH: usize = 20;

    pub fn answer_limit(self) -> usize {
        match self {
            Self::PullFiles { .. } => 16 * 1024 * 1024,
            Self::PullReviews { .. } | Self::PullComments { .. } => 8 * 1024 * 1024,
            Self::IssuesSince { .. }
            | Self::IssueTimeline { .. }
            | Self::CheckRuns { .. }
            | Self::Issues { .. }
            | Self::Pulls { .. }
            | Self::PullsOfBranch { .. }
            | Self::OpenPullsOfBranch { .. }
            | Self::IssueComments { .. } => 4 * 1024 * 1024,
            Self::Issue(_) | Self::PullRequest(_) | Self::CombinedStatus { .. } => 1024 * 1024,
            _ => 64 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubReadInputError {
    Repository,
    Number,
}

impl GithubRepository {
    pub fn new(owner: &str, name: &str) -> Result<Self, GithubReadInputError> {
        let owner_ok = owner.starts_with(|first: char| first.is_ascii_alphanumeric())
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

    pub fn by_id(id: u64) -> Result<Self, GithubReadInputError> {
        if id == 0 {
            return Err(GithubReadInputError::Repository);
        }
        Ok(Self {
            address: Address::Id(id),
        })
    }

    pub fn owner(&self) -> Option<&str> {
        match &self.address {
            Address::Named { owner, .. } => Some(owner),
            Address::Id(_) => None,
        }
    }

    pub fn name(&self) -> Option<&str> {
        match &self.address {
            Address::Named { name, .. } => Some(name),
            Address::Id(_) => None,
        }
    }

    pub fn label(&self) -> String {
        match &self.address {
            Address::Named { owner, name } => format!("{owner}/{name}"),
            Address::Id(id) => format!("#{id}"),
        }
    }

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
            GithubReadKind::PullComments { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/pulls/{number}/comments?per_page=100&page={page}")
            }
            GithubReadKind::PullFiles { number, page }
                if number > 0
                    && page >= 1
                    && (page - 1).saturating_mul(GithubReadKind::PULL_FILES_PER_PAGE)
                        < GithubReadKind::MAX_PULL_FILES =>
            {
                format!(
                    "{root}/pulls/{number}/files?per_page={}&page={page}",
                    GithubReadKind::PULL_FILES_PER_PAGE
                )
            }
            GithubReadKind::CombinedStatus { sha } => {
                format!("{root}/commits/{}/status?per_page=100", sha.as_str())
            }
            GithubReadKind::Issues {
                state,
                page,
                per_page,
            } if page >= 1
                && (GithubReadKind::MIN_PER_PAGE..=GithubReadKind::ISSUES_PER_PAGE)
                    .contains(&per_page)
                && (page - 1).saturating_mul(per_page) < GithubReadKind::MAX_ISSUE_ENTRIES =>
            {
                format!(
                    "{root}/issues?{}&per_page={per_page}&page={page}",
                    state.query()
                )
            }
            GithubReadKind::Pulls { state, per_page }
                if (GithubReadKind::MIN_PER_PAGE..=GithubReadKind::ISSUES_PER_PAGE)
                    .contains(&per_page) =>
            {
                format!("{root}/pulls?{}&per_page={per_page}", state.query())
            }
            GithubReadKind::PullsOfBranch { branch } => {
                format!("{root}/pulls?state=all&{}", self.of_branch(&branch)?)
            }
            GithubReadKind::OpenPullsOfBranch { branch } => {
                format!("{root}/pulls?state=open&{}", self.of_branch(&branch)?)
            }
            GithubReadKind::IssueComments { number, page }
                if number > 0 && (1..=GithubReadKind::MAX_LIST_PAGES).contains(&page) =>
            {
                format!("{root}/issues/{number}/comments?per_page=100&page={page}")
            }
            _ => return Err(GithubReadInputError::Number),
        })
    }

    fn of_branch(&self, branch: &BranchName) -> Result<String, GithubReadInputError> {
        let owner = self.owner().ok_or(GithubReadInputError::Repository)?;
        Ok(format!(
            "sort=updated&direction=desc&per_page={}&head={owner}:{}",
            GithubReadKind::PULLS_OF_A_BRANCH,
            branch.query()
        ))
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
            GithubWriteKind::DeleteCommentReaction {
                comment_id,
                reaction_id,
            } if comment_id > 0 && reaction_id > 0 => {
                format!("{root}/issues/comments/{comment_id}/reactions/{reaction_id}")
            }
            GithubWriteKind::PullMerge { number } if number > 0 => {
                format!("{root}/pulls/{number}/merge")
            }
            GithubWriteKind::Issue => format!("{root}/issues"),
            _ => return Err(GithubReadInputError::Number),
        })
    }
}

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
        let open = |page, per_page| GithubReadKind::Issues {
            state: GithubListedState::Open,
            page,
            per_page,
        };
        assert_eq!(
            repo.path(open(3, 50)).unwrap(),
            "repos/nessalabs/nessa-agent/issues?state=open&sort=created&direction=desc&per_page=50&page=3"
        );
        let pulls = |per_page| GithubReadKind::Pulls {
            state: GithubListedState::Closed,
            per_page,
        };
        assert_eq!(
            repo.path(pulls(30)).unwrap(),
            "repos/nessalabs/nessa-agent/pulls?state=closed&sort=updated&direction=desc&per_page=30"
        );
        let of_branch = |name: &str| GithubReadKind::PullsOfBranch {
            branch: BranchName::parse(name).unwrap(),
        };
        assert_eq!(
            repo.path(of_branch("fix/a&b #1é")).unwrap(),
            "repos/nessalabs/nessa-agent/pulls?state=all&sort=updated&direction=desc&per_page=20&head=nessalabs:fix%2Fa%26b%20%231%C3%A9"
        );
        assert_eq!(
            repo.path(GithubReadKind::OpenPullsOfBranch {
                branch: BranchName::parse("fix").unwrap(),
            })
            .unwrap(),
            "repos/nessalabs/nessa-agent/pulls?state=open&sort=updated&direction=desc&per_page=20&head=nessalabs:fix"
        );
        assert_eq!(
            GithubRepository::by_id(7).unwrap().path(of_branch("main")),
            Err(GithubReadInputError::Repository)
        );
        assert_eq!(
            BranchName::parse(&"b".repeat(200)).unwrap().as_str().len(),
            200
        );
        for wrong in ["", "a\nb", &"b".repeat(201)] {
            assert!(BranchName::parse(wrong).is_none(), "{wrong:?}");
        }
        for kind in [open(0, 50), open(1, 51), open(2001, 50), pulls(4)] {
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
    fn a_pull_request_is_read_and_merged_at_fixed_paths() {
        let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        let files = |number, page| GithubReadKind::PullFiles { number, page };
        let comments = |number, page| GithubReadKind::PullComments { number, page };
        assert_eq!(
            repo.path(files(9, 100)).unwrap(),
            "repos/nessalabs/nessa-agent/pulls/9/files?per_page=30&page=100"
        );
        assert_eq!(
            repo.path(comments(9, 2)).unwrap(),
            "repos/nessalabs/nessa-agent/pulls/9/comments?per_page=100&page=2"
        );
        for kind in [
            files(0, 1),
            files(9, 0),
            files(9, 101),
            comments(0, 1),
            comments(9, 0),
            comments(9, 11),
        ] {
            assert_eq!(repo.path(kind), Err(GithubReadInputError::Number));
        }
        assert_eq!(
            repo.write_path(GithubWriteKind::PullMerge { number: 9 })
                .unwrap(),
            "repos/nessalabs/nessa-agent/pulls/9/merge"
        );
        assert_eq!(
            repo.write_path(GithubWriteKind::PullMerge { number: 0 }),
            Err(GithubReadInputError::Number)
        );
        assert_eq!(
            repo.write_path(GithubWriteKind::Issue).unwrap(),
            "repos/nessalabs/nessa-agent/issues"
        );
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
}
