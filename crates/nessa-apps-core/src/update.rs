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
    pub installed: VersionTrust,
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
        trust
            if trust.installs_on_check()
                && facts.installed.installs_on_check()
                && !facts.widens_permissions =>
        {
            UpdateDecision::Install
        }
        _ => UpdateDecision::AskPerson,
    }
}

pub fn trust_of(install: bool, made_by_nessa: bool, install_on_check: bool) -> VersionTrust {
    match (install, made_by_nessa, install_on_check) {
        (false, _, _) => VersionTrust::Blocked,
        (true, true, _) => VersionTrust::MadeByNessa,
        (true, false, true) => VersionTrust::ApprovedByTeam,
        (true, false, false) => VersionTrust::Local,
    }
}

pub fn widens<T: PartialEq>(asked_before: &[T], asks: &[T]) -> bool {
    asks.iter().any(|ask| !asked_before.contains(ask))
}

#[cfg(test)]
mod tests {
    use super::{decide, trust_of, widens, UpdateDecision, UpdateFacts, VersionTrust};

    fn facts(installed: VersionTrust, trust: VersionTrust, widens: bool) -> UpdateFacts {
        UpdateFacts {
            installed,
            trust,
            signature_ok: true,
            widens_permissions: widens,
        }
    }

    #[test]
    fn spec_plugin_005_local_update_asks_again() {
        for trust in [
            VersionTrust::MadeByNessa,
            VersionTrust::ApprovedByTeam,
            VersionTrust::Local,
        ] {
            assert_eq!(
                decide(facts(VersionTrust::Local, trust, false)),
                UpdateDecision::AskPerson,
                "{trust:?}"
            );
            assert_eq!(
                decide(facts(trust, VersionTrust::Local, false)),
                UpdateDecision::AskPerson,
                "{trust:?}"
            );
        }
        assert_eq!(
            decide(facts(
                VersionTrust::ApprovedByTeam,
                VersionTrust::ApprovedByTeam,
                false
            )),
            UpdateDecision::Install
        );
    }

    #[test]
    fn spec_plugin_005_wider_update_asks_again() {
        assert!(widens(&["list", "read"], &["list", "read", "github"]));
        assert!(!widens(&["list", "read", "send"], &["read", "list"]));
        assert!(!widens::<&str>(&[], &[]));
        assert!(widens(&[], &["list"]));
        for trust in [VersionTrust::MadeByNessa, VersionTrust::ApprovedByTeam] {
            assert_eq!(
                decide(facts(trust, trust, true)),
                UpdateDecision::AskPerson,
                "{trust:?}"
            );
        }
    }

    #[test]
    fn spec_plugin_005_blocked_cannot_set_up() {
        for installed in [
            VersionTrust::MadeByNessa,
            VersionTrust::ApprovedByTeam,
            VersionTrust::Local,
        ] {
            assert_eq!(
                decide(facts(installed, VersionTrust::Blocked, false)),
                UpdateDecision::Refuse
            );
        }
        assert_eq!(
            decide(UpdateFacts {
                signature_ok: false,
                ..facts(
                    VersionTrust::ApprovedByTeam,
                    VersionTrust::ApprovedByTeam,
                    false
                )
            }),
            UpdateDecision::Refuse
        );
    }

    #[test]
    fn spec_plugin_018_shipped_never_blocked() {
        for made_by_nessa in [false, true] {
            for install_on_check in [false, true] {
                assert_eq!(
                    trust_of(false, made_by_nessa, install_on_check),
                    VersionTrust::Blocked
                );
            }
        }
        assert_eq!(trust_of(true, true, false), VersionTrust::MadeByNessa);
        assert_eq!(trust_of(true, true, true), VersionTrust::MadeByNessa);
        assert_eq!(trust_of(true, false, true), VersionTrust::ApprovedByTeam);
        assert_eq!(trust_of(true, false, false), VersionTrust::Local);
    }
}
