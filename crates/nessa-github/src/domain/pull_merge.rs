use super::CommitSha;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeMethod {
    Squash,
    Merge,
    Rebase,
}

impl MergeMethod {
    pub const ALL: [Self; 3] = [Self::Squash, Self::Merge, Self::Rebase];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|method| method.as_str() == value)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Squash => "squash",
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }

    pub fn repository_setting(self) -> &'static str {
        match self {
            Self::Squash => "allow_squash_merge",
            Self::Merge => "allow_merge_commit",
            Self::Rebase => "allow_rebase_merge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullMerge {
    pub number: u64,
    pub head: CommitSha,
    pub method: MergeMethod,
}
