use crate::update::{decide, trust_of, widens, UpdateDecision, UpdateFacts, VersionTrust};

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
        installed: any_trust(),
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
        assert!(facts.installed.installs_on_check());
        assert!(facts.signature_ok);
        assert!(!facts.widens_permissions);
    }
    if facts.trust == VersionTrust::Local || facts.installed == VersionTrust::Local {
        assert_ne!(decision, UpdateDecision::Install);
    }
    if facts.trust == VersionTrust::Blocked {
        assert_eq!(decision, UpdateDecision::Refuse);
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_plugin_005_an_update_widens_exactly_when_it_asks_something_not_asked_before() {
    let before: [u8; 3] = kani::any();
    let asks: [u8; 3] = kani::any();
    let before_len: usize = kani::any();
    let asks_len: usize = kani::any();
    kani::assume(before_len <= 3 && asks_len <= 3);
    let before = &before[..before_len];
    let asks = &asks[..asks_len];
    let wider = widens(before, asks);
    kani::cover!(wider);
    kani::cover!(!wider);
    let index: usize = kani::any();
    kani::assume(index < asks.len());
    if !wider {
        assert!(before.contains(&asks[index]));
    }
    if !before.contains(&asks[index]) {
        assert!(wider);
    }
}

#[kani::proof]
fn proof_plugin_018_made_by_nessa_and_blocked_are_never_one_answer() {
    let install: bool = kani::any();
    let made_by_nessa: bool = kani::any();
    let install_on_check: bool = kani::any();
    let trust = trust_of(install, made_by_nessa, install_on_check);
    kani::cover!(trust == VersionTrust::Blocked);
    kani::cover!(trust == VersionTrust::MadeByNessa);
    kani::cover!(trust == VersionTrust::ApprovedByTeam);
    kani::cover!(trust == VersionTrust::Local);
    if !install {
        assert_eq!(trust, VersionTrust::Blocked);
    }
    if trust == VersionTrust::MadeByNessa {
        assert!(install && made_by_nessa);
    }
    if trust == VersionTrust::ApprovedByTeam {
        assert!(install && !made_by_nessa && install_on_check);
    }
    if trust == VersionTrust::Local {
        assert!(install && !made_by_nessa && !install_on_check);
    }
}
