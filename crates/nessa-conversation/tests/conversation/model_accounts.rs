use super::*;

fn group(name: &str) -> GroupId {
    GroupId::new(name).unwrap()
}

fn subsets() -> Vec<BTreeSet<EgressProvider>> {
    (0..4u8)
        .map(|bits| {
            PROVIDERS
                .iter()
                .enumerate()
                .filter(|(index, _)| bits & (1 << index) != 0)
                .map(|(_, provider)| *provider)
                .collect()
        })
        .collect()
}

fn accounts(keys: &[(GroupId, BTreeSet<EgressProvider>)]) -> ModelAccounts {
    let mut built = ModelAccounts::empty();
    for (group, providers) in keys {
        for provider in providers {
            built = built.apply(&ModelAccountChange::KeySet {
                group: group.clone(),
                provider: *provider,
            });
        }
    }
    built
}

#[test]
fn spec_macc_005_payer_is_the_team_or_the_root() {
    let root = group("group-root");
    let middle = group("group-middle");
    let team = group("group-team");
    for root_keys in subsets() {
        for middle_keys in subsets() {
            for team_keys in subsets() {
                let accounts = accounts(&[
                    (root.clone(), root_keys.clone()),
                    (middle.clone(), middle_keys.clone()),
                    (team.clone(), team_keys.clone()),
                ]);
                for owning in [&team, &middle, &root] {
                    for provider in PROVIDERS {
                        let owning_has = accounts.has_key(owning, provider);
                        let root_has = root_keys.contains(&provider);
                        match payer(&accounts, owning, &root, provider) {
                            Ok(paid) if owning_has => {
                                assert_eq!(paid.group, owning.as_str());
                                assert!(!paid.fallback);
                                let kind = if owning == &root {
                                    PayerKind::Organization
                                } else {
                                    PayerKind::Team
                                };
                                assert_eq!(paid.kind, kind);
                            }
                            Ok(paid) => {
                                assert!(root_has);
                                assert_eq!(paid.group, root.as_str());
                                assert_eq!(paid.kind, PayerKind::Organization);
                                assert!(paid.fallback);
                                assert_ne!(owning, &root);
                            }
                            Err(PayerMissing) => assert!(!owning_has && !root_has),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn spec_macc_005_a_parent_key_never_pays_for_a_child_team() {
    let root = group("group-root");
    let middle = group("group-middle");
    let team = group("group-team");
    let accounts = accounts(&[(middle, PROVIDERS.into_iter().collect())]);
    assert_eq!(
        payer(&accounts, &team, &root, EgressProvider::Anthropic),
        Err(PayerMissing)
    );
}

#[test]
fn every_change_moves_the_revision_and_empty_accounts_are_dropped() {
    let team = group("group-team");
    let set = ModelAccounts::empty().apply(&ModelAccountChange::KeySet {
        group: team.clone(),
        provider: EgressProvider::Openai,
    });
    assert_eq!(set.revision.get(), 1);
    assert_eq!(
        set.keys(&team),
        [EgressProvider::Openai].into_iter().collect()
    );
    let again = set.apply(&ModelAccountChange::KeySet {
        group: team.clone(),
        provider: EgressProvider::Openai,
    });
    assert_eq!(again.revision.get(), 2);
    let cleared = again.apply(&ModelAccountChange::KeyCleared {
        group: team.clone(),
        provider: EgressProvider::Openai,
    });
    assert_eq!(cleared.revision.get(), 3);
    assert!(cleared.accounts.is_empty());
    let absent = cleared.apply(&ModelAccountChange::KeyCleared {
        group: team,
        provider: EgressProvider::Anthropic,
    });
    assert_eq!(absent.revision.get(), 4);
    assert!(absent.accounts.is_empty());
}

#[test]
fn spec_macc_005_a_team_falls_back_only_for_a_key_the_organization_holds() {
    let root = group("group-root");
    let team = group("group-team");
    let full = accounts(&[(team.clone(), PROVIDERS.into_iter().collect())]);
    assert!(!full.falls_back(&team, &root));
    assert!(!ModelAccounts::empty().falls_back(&team, &root));
    let rooted = accounts(&[(root.clone(), [EgressProvider::Openai].into_iter().collect())]);
    assert!(rooted.falls_back(&team, &root));
    assert!(!rooted.falls_back(&root, &root));
    let covered = accounts(&[
        (root.clone(), [EgressProvider::Openai].into_iter().collect()),
        (team.clone(), [EgressProvider::Openai].into_iter().collect()),
    ]);
    assert!(!covered.falls_back(&team, &root));
}
