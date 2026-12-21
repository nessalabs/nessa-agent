use crate::update::{decide, UpdateDecision, UpdateFacts, VersionTrust};

fn any_trust() -> VersionTrust {
    match kani::any::<u8>() & 3 {
        0 => VersionTrust::MadeByNessa,
        1 => VersionTrust::ApprovedByTeam,
        2 => VersionTrust::Local,
        _ => VersionTrust::Blocked,
    }
}

#[kani::proof]
fn proof_plugin_005_install_without_asking_only_when_vouched_signed_and_not_wider() {
    let facts = UpdateFacts {
        trust: any_trust(),
        signature_ok: kani::any(),
        widens_permissions: kani::any(),
    };
    let decision = decide(facts);
    kani::cover!(decision == UpdateDecision::Install);
    kani::cover!(decision == UpdateDecision::AskPerson);
    kani::cover!(decision == UpdateDecision::Refuse);
    if decision == UpdateDecision::Install {
        assert!(facts.trust.installs_on_check());
        assert!(facts.signature_ok);
        assert!(!facts.widens_permissions);
    }
    if facts.trust == VersionTrust::Local {
        assert_eq!(decision, UpdateDecision::AskPerson);
    }
    if facts.trust == VersionTrust::Blocked {
        assert_eq!(decision, UpdateDecision::Refuse);
    }
}
