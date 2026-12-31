use nessa_databases_talk::NotCopied;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnDatabases {
    pub found: Vec<OwnDatabase>,
    pub is_all: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnDatabase {
    pub path: String,
    pub missing: Option<WhyMissing>,
    pub set_back: Option<SetBack>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetBack {
    pub times: u32,
    pub is_over: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyMissing {
    InUse,
    TooLarge,
    TooSlow,
    NoRoom,
    NotIgnored,
    NotLookedFor,
    Address,
    Failed,
}

impl From<NotCopied> for WhyMissing {
    fn from(why: NotCopied) -> Self {
        match why {
            NotCopied::InUse => Self::InUse,
            NotCopied::TooLarge => Self::TooLarge,
            NotCopied::TooSlow => Self::TooSlow,
            NotCopied::NoRoom => Self::NoRoom,
            NotCopied::NotThere | NotCopied::Failed => Self::Failed,
        }
    }
}

impl WhyMissing {
    pub fn may_pass(self) -> bool {
        match self {
            Self::InUse | Self::TooLarge | Self::TooSlow | Self::NoRoom | Self::Failed => true,
            Self::NotIgnored | Self::NotLookedFor | Self::Address => false,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::InUse => "in use",
            Self::TooLarge => "too large",
            Self::TooSlow => "too slow",
            Self::NoRoom => "no room",
            Self::NotIgnored => "not ignored by git",
            Self::NotLookedFor => "in a place without a look",
            Self::Address => "its addresses can't name the worktree",
            Self::Failed => "not readable",
        }
    }
}
