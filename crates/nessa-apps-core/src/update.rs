#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum VersionTrust {
    MadeByNessa,
    ApprovedByTeam,
    Local,
    Blocked,
}

impl VersionTrust {
    pub fn installs_on_check(self) -> bool {
        matches!(self, Self::MadeByNessa | Self::ApprovedByTeam)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateFacts {
    pub trust: VersionTrust,
    pub signature_ok: bool,
    pub widens_permissions: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateDecision {
    Install,
    AskPerson,
    Refuse,
}

pub fn decide(facts: UpdateFacts) -> UpdateDecision {
    match facts.trust {
        VersionTrust::Blocked => UpdateDecision::Refuse,
        VersionTrust::MadeByNessa | VersionTrust::ApprovedByTeam if !facts.signature_ok => {
            UpdateDecision::Refuse
        }
        trust if trust.installs_on_check() && !facts.widens_permissions => UpdateDecision::Install,
        _ => UpdateDecision::AskPerson,
    }
}
