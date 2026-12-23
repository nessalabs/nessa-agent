use nessa_sync::publishing::domain::{Id, Phase};

pub type Standing = nessa_sync::publishing::domain::Standing<String>;

pub type Item = nessa_sync::publishing::domain::Item<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountStanding {
    pub standing: Standing,
    pub last_copied_at_ms: Option<u64>,
}

impl AccountStanding {
    pub fn account(&self) -> &Id {
        &self.standing.account
    }

    pub fn copies(&self) -> bool {
        matches!(self.standing.phase, Phase::Starting | Phase::On)
    }

    pub fn copies_for_another(&self, person: &str) -> bool {
        self.copies() && self.standing.owner.as_deref() != Some(person)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptItem {
    pub item: Item,
    pub left_out: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByPerson {
    pub organization: String,
    pub principal: String,
    pub credential: String,
    pub account: Option<String>,
}

impl ByPerson {
    #[must_use]
    pub fn may_ask_for(&self, account: &str) -> bool {
        self.account.as_deref().is_none_or(|one| one == account)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaveOut {
    pub account: Id,
    pub artifact: Id,
    pub left_out: bool,
    pub by: ByPerson,
    pub request: String,
    pub at_ms: u64,
}

impl LeaveOut {
    pub fn what(&self) -> &'static str {
        if self.left_out {
            "leave_out"
        } else {
            "copy"
        }
    }

    pub fn receipt(&self) -> String {
        let (account, artifact) = (self.account.as_str(), self.artifact.as_str());
        format!("{account} {artifact} {}", self.what())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub account: Option<String>,
    pub artifact: Option<String>,
    pub asked: Option<&'static str>,
    pub by: Option<ByPerson>,
    pub cause: &'static str,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyEvent {
    pub account: Option<String>,
    pub artifact: Option<String>,
    pub asked: Option<String>,
    pub before: String,
    pub after: String,
    pub cause: String,
    pub principal: Option<String>,
    pub at_ms: u64,
}
