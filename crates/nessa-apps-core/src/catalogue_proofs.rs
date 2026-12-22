use crate::catalogue::{offered, Candidate};
use crate::update::{trust_of, VersionTrust};

fn any_candidate() -> Candidate<u8, ()> {
    Candidate {
        app: kani::any::<u8>() & 1,
        digest: kani::any::<u8>() & 1,
        trust: trust_of(kani::any(), kani::any(), kani::any()),
        entry: (),
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_plugin_018_catalogue_lists_each_version_once_and_no_installed_app() {
    let candidates = vec![any_candidate(), any_candidate(), any_candidate()];
    let installed = kani::any::<u8>() & 1;
    let listed = offered(candidates.clone(), vec![installed]);
    kani::cover!(listed.is_empty());
    kani::cover!(listed.len() == 2);
    kani::cover!(listed
        .iter()
        .any(|entry| entry.trust == VersionTrust::MadeByNessa));
    kani::cover!(listed
        .iter()
        .any(|entry| entry.trust == VersionTrust::ApprovedByTeam));
    for (index, entry) in listed.iter().enumerate() {
        assert_ne!(entry.app, installed);
        assert!(entry.trust.installs_on_check());
        assert!(candidates.contains(entry));
        for later in &listed[index + 1..] {
            assert!((later.app, later.digest) != (entry.app, entry.digest));
        }
    }
    for candidate in &candidates {
        let same = |other: &Candidate<u8, ()>| {
            (other.app, other.digest) == (candidate.app, candidate.digest)
        };
        let entry = listed.iter().find(|entry| same(entry));
        let blocked = candidates
            .iter()
            .any(|other| same(other) && other.trust == VersionTrust::Blocked);
        kani::cover!(blocked && entry.is_none() && candidate.trust.installs_on_check());
        if blocked {
            assert!(entry.is_none());
            continue;
        }
        if candidate.app == installed {
            assert!(entry.is_none());
            continue;
        }
        if candidate.trust == VersionTrust::MadeByNessa {
            assert_eq!(
                entry.map(|entry| entry.trust),
                Some(VersionTrust::MadeByNessa)
            );
        }
        if candidate.trust.installs_on_check() {
            assert!(entry.is_some());
        }
    }
}
