use nessa_databases_talk::NotCopied;
use std::path::PathBuf;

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
    pub is_on_a_server: bool,
    pub name_there: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCopy {
    pub chat: String,
    pub project: PathBuf,
    pub source: String,
    pub host: String,
    pub port: String,
    pub name: String,
}

impl ServerCopy {
    pub fn is_the_same(&self, other: &Self) -> bool {
        (&self.host, &self.port, &self.name) == (&other.host, &other.port, &other.name)
    }
}

const MOST_REQUESTS_KEPT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetBack {
    pub times: u32,
    pub is_over: bool,
    pub requests: Vec<String>,
}

impl SetBack {
    pub fn begun(before: Option<Self>, request: &str) -> Self {
        let Self {
            times,
            mut requests,
            ..
        } = before.unwrap_or_default();
        requests.push(request.to_owned());
        let old = requests.len().saturating_sub(MOST_REQUESTS_KEPT);
        Self {
            times: times + 1,
            is_over: false,
            requests: requests.split_off(old),
        }
    }

    pub fn ended(self) -> Self {
        Self {
            is_over: true,
            ..self
        }
    }

    pub fn is_done_by(&self, request: &str) -> Option<bool> {
        let at = self.requests.iter().position(|one| one == request)?;
        Some(self.is_over && at + 1 == self.requests.len())
    }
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
    ServerOff,
    NotAllowed,
    NoProgram,
    Shared,
}

impl From<NotCopied> for WhyMissing {
    fn from(why: NotCopied) -> Self {
        match why {
            NotCopied::InUse => Self::InUse,
            NotCopied::TooLarge => Self::TooLarge,
            NotCopied::TooSlow => Self::TooSlow,
            NotCopied::NoRoom => Self::NoRoom,
            NotCopied::ServerOff => Self::ServerOff,
            NotCopied::NotAllowed => Self::NotAllowed,
            NotCopied::NoProgram => Self::NoProgram,
            NotCopied::NotThere | NotCopied::Failed => Self::Failed,
        }
    }
}

impl WhyMissing {
    pub fn may_pass(self) -> bool {
        match self {
            Self::InUse | Self::TooLarge | Self::TooSlow | Self::NoRoom | Self::Failed => true,
            Self::ServerOff | Self::NotAllowed | Self::NoProgram => true,
            Self::NotIgnored | Self::NotLookedFor | Self::Address | Self::Shared => false,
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
            Self::ServerOff => "its server can't be reached",
            Self::NotAllowed => "its user can't sign in there, or may not make databases",
            Self::NoProgram => "no pg_dump for it",
            Self::Shared => "on another computer",
        }
    }
}
