use super::tests::{bootstrap, open_store, open_store_with_config};
use super::*;
use nessa_auth::application::ports::Clock;
use std::fs;

fn panel_grants() -> Vec<&'static str> {
    nessa_types::permissions::work_and(&["machines.read", "agents.read", "organization.manage"])
}

struct At(u64);

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1000
    }
}

fn owner_store(root: &Path) -> LocalCredentialStore {
    let store = open_store(root.join("auth/credentials.v1.json")).unwrap();
    let mut request = bootstrap();
    request.expires_at = None;
    store.bootstrap(request).unwrap();
    store
}

fn provision_panel(store: &LocalCredentialStore, id: &str, at: u64) {
    store
        .provision_surface(
            "nessa-panel",
            format!("provision-{id}"),
            id.into(),
            panel_grants().into_iter().map(Into::into).collect(),
            at,
            None,
        )
        .unwrap();
}

fn issued(outcome: IssueCredentialOutcome) -> CredentialMetadataDto {
    match outcome {
        IssueCredentialOutcome::Issued { metadata, .. } => metadata,
        _ => panic!("expected a new credential"),
    }
}

fn metadata(store: &LocalCredentialStore, id: &str) -> CredentialMetadataDto {
    let slot = store.registry().unwrap();
    slot.as_ref()
        .unwrap()
        .credentials
        .iter()
        .find(|entry| entry.metadata.id == id)
        .unwrap()
        .metadata
        .clone()
}

fn actions(metadata: &CredentialMetadataDto) -> Vec<String> {
    let mut actions: Vec<_> = metadata
        .grants
        .iter()
        .map(|grant| grant.action.clone())
        .collect();
    actions.sort();
    actions
}

#[test]
fn a_window_joins_the_panel_with_its_grants_and_ends_nothing() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    provision_panel(&store, "panel-one", 110);
    let first = issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), Some(380))
            .unwrap(),
    );
    let second = issued(
        store
            .issue_window("window-two".into(), "panel-one", &At(121), Some(379))
            .unwrap(),
    );
    for window in [&first, &second] {
        assert_eq!(window.principal_id, PANEL_PRINCIPAL);
        assert_eq!(actions(window), actions(&metadata(&store, "panel-one")));
        assert_eq!(window.expires_at, Some(500));
    }
    for id in ["owner-credential", "panel-one", "window-one", "window-two"] {
        assert_eq!(metadata(&store, id).revoked_at, None, "{id}");
    }
    drop(store);
    open_store(root.path().join("auth/credentials.v1.json")).unwrap();
}

fn change_panel_grants(path: &Path, change: impl FnOnce(&mut Vec<serde_json::Value>)) {
    let mut stored: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let panel = stored["credentials"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["metadata"]["id"] == "panel-one")
        .unwrap();
    change(panel["metadata"]["grants"].as_array_mut().unwrap());
    fs::write(path, stored.to_string()).unwrap();
}

#[test]
fn spec_authz_009_a_window_joins_a_panel_with_an_unknown_word_without_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = owner_store(root.path());
    provision_panel(&store, "panel-one", 110);
    drop(store);
    change_panel_grants(&path, |grants| {
        let grant = grants
            .iter_mut()
            .find(|grant| grant["action"] == "agents.read")
            .unwrap();
        grant["action"] = "nobody.used".into();
    });
    let store = open_store(&path).unwrap();
    let window = issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), None)
            .unwrap(),
    );
    let mut left = actions(&metadata(&store, "panel-one"));
    left.retain(|action| action != "nobody.used");
    assert_eq!(actions(&window), left);
    assert!(!left.contains(&"agents.read".to_owned()));
    drop(store);

    change_panel_grants(&path, |grants| {
        grants.retain(|grant| grant["action"] == "nobody.used");
    });
    let store = open_store(&path).unwrap();
    assert!(matches!(
        store.issue_window("window-two".into(), "owner-credential", &At(121), None),
        Err(LocalStoreError::Conflict)
    ));
}

#[test]
fn a_host_with_no_panel_gives_the_window_the_owner() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    let window = issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), None)
            .unwrap(),
    );
    assert_eq!(window.principal_id, "owner");
    assert_eq!(actions(&window), nessa_types::permissions::MANAGE);
    assert_eq!(metadata(&store, "owner-credential").revoked_at, None);
    provision_panel(&store, "panel-one", 130);
    assert_eq!(metadata(&store, "window-one").revoked_at, Some(130));
    assert_eq!(metadata(&store, "owner-credential").revoked_at, None);
}

#[test]
fn a_claim_from_an_ended_or_unknown_minter_issues_nothing() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    provision_panel(&store, "panel-one", 110);
    issued(
        store
            .issue_window("window-one".into(), "panel-one", &At(120), None)
            .unwrap(),
    );
    store
        .revoke_sync(RevokeCredentialRequest {
            request_id: "revoke-window".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "window-one".into(),
            revoked_at: 121,
        })
        .unwrap();
    for minter in ["window-one", "missing"] {
        assert!(matches!(
            store.issue_window(format!("from-{minter}"), minter, &At(122), None),
            Err(LocalStoreError::NotFound)
        ));
    }
    provision_panel(&store, "panel-two", 123);
    assert!(matches!(
        store.issue_window("from-old-panel".into(), "panel-one", &At(124), None),
        Err(LocalStoreError::NotFound)
    ));
}

#[test]
fn a_claim_whose_grant_source_ended_after_it_was_read_issues_nothing() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    provision_panel(&store, "panel-one", 110);
    let request = store
        .window_request("window-one".into(), "owner-credential", 120)
        .unwrap();
    store
        .revoke_sync(RevokeCredentialRequest {
            request_id: "revoke-panel".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "panel-one".into(),
            revoked_at: 120,
        })
        .unwrap();
    assert!(matches!(
        store.commit_window(request, "owner-credential", &At(120), None),
        Err(LocalStoreError::Conflict)
    ));
    assert!(!store
        .registry()
        .unwrap()
        .as_ref()
        .unwrap()
        .credentials
        .iter()
        .any(|entry| entry.metadata.id == "window-one"));
}

#[test]
fn a_minter_that_expires_while_the_claim_waits_issues_nothing() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(110), Some(10))
            .unwrap(),
    );
    let request = store
        .window_request("window-two".into(), "window-one", 119)
        .unwrap();
    assert!(matches!(
        store.commit_window(request, "window-one", &At(121), Some(10)),
        Err(LocalStoreError::NotFound)
    ));
    let request = store
        .window_request("window-three".into(), "owner-credential", 119)
        .unwrap();
    let window = issued(
        store
            .commit_window(request, "owner-credential", &At(125), Some(10))
            .unwrap(),
    );
    assert_eq!((window.issued_at, window.expires_at), (125, Some(135)));
}

#[test]
fn provisioning_the_panel_and_recovering_the_owner_end_every_window() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    provision_panel(&store, "panel-one", 110);
    issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), None)
            .unwrap(),
    );
    store
        .provision_surface(
            "nessa-mcp",
            "provision-mcp".into(),
            "mcp-one".into(),
            vec!["machines.read".into(), "agents.read".into()],
            121,
            None,
        )
        .unwrap();
    assert_eq!(metadata(&store, "window-one").revoked_at, None);
    provision_panel(&store, "panel-two", 122);
    assert_eq!(metadata(&store, "window-one").revoked_at, Some(122));
    issued(
        store
            .issue_window("window-two".into(), "panel-two", &At(123), None)
            .unwrap(),
    );
    store
        .recover_owner("owner-two".into(), &["organization.manage"], 124, None)
        .unwrap();
    assert_eq!(metadata(&store, "window-two").revoked_at, Some(124));
    assert_eq!(metadata(&store, "panel-two").revoked_at, None);
    assert_eq!(metadata(&store, "mcp-one").revoked_at, None);
}

#[test]
fn live_windows_are_capped_and_leave_room_for_the_operator() {
    let root = tempfile::tempdir().unwrap();
    let store = owner_store(root.path());
    for index in 0..WINDOW_LIMIT {
        issued(
            store
                .issue_window(
                    format!("window-{index}"),
                    "owner-credential",
                    &At(120),
                    None,
                )
                .unwrap(),
        );
    }
    assert!(matches!(
        store.issue_window("one-too-many".into(), "owner-credential", &At(120), None),
        Err(LocalStoreError::Capacity)
    ));

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = open_store_with_config(
        &path,
        LocalStoreConfig {
            max_credentials: RESERVED_ROOM + 2,
            ..LocalStoreConfig::default()
        },
    )
    .unwrap();
    let mut request = bootstrap();
    request.expires_at = None;
    store.bootstrap(request).unwrap();
    issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), None)
            .unwrap(),
    );
    assert!(matches!(
        store.issue_window("window-two".into(), "owner-credential", &At(121), None),
        Err(LocalStoreError::Capacity)
    ));
    store
        .recover_owner("owner-two".into(), &["organization.manage"], 122, None)
        .unwrap();
}

#[test]
fn a_live_window_on_another_principal_than_the_catalogue_owner_is_refused_on_load() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = owner_store(root.path());
    issued(
        store
            .issue_window("window-one".into(), "owner-credential", &At(120), None)
            .unwrap(),
    );
    drop(store);
    let mut registry: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    registry["principals"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": PANEL_PRINCIPAL, "kind": "integration"
        }));
    registry["memberships"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": PANEL_PRINCIPAL, "principalId": PANEL_PRINCIPAL, "organizationId": "org-1",
            "role": "admin", "state": "active"
        }));
    fs::write(&path, serde_json::to_vec(&registry).unwrap()).unwrap();
    assert!(matches!(
        open_store(&path),
        Err(LocalStoreError::InvalidRegistry {
            fault: CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialBinding),
            ..
        })
    ));
}

#[test]
fn window_steps_in_random_order_follow_the_window_credential_model() {
    struct Seeded(u64);
    impl Seeded {
        fn below(&mut self, bound: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % bound as u64) as usize
        }
    }
    for seed in 1..=60u64 {
        let root = tempfile::tempdir().unwrap();
        let store = owner_store(root.path());
        let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut owner = "owner-credential".to_owned();
        let mut panel: Option<String> = None;
        if random.below(2) == 0 {
            panel = Some("panel-0".into());
            provision_panel(&store, "panel-0", 101);
        }
        let mut windows: Vec<(String, String, String, Option<String>)> = Vec::new();
        let mut code: Option<String> = None;
        for step in 0..40u64 {
            let at = 110 + step;
            let live = |id: &str| metadata(&store, id).revoked_at.is_none();
            match random.below(6) {
                0 | 1 => {
                    let mut sources = vec![owner.clone()];
                    sources.extend(panel.clone());
                    sources.extend(
                        windows
                            .iter()
                            .map(|(id, ..)| id.clone())
                            .filter(|id| live(id)),
                    );
                    code = Some(sources[random.below(sources.len())].clone());
                }
                2 => {
                    if let Some(minter) = code.take() {
                        let id = format!("window-{seed}-{step}");
                        let answer = store.issue_window(id.clone(), &minter, &At(at), None);
                        if live(&minter)
                            && windows.iter().filter(|(id, ..)| live(id)).count() < WINDOW_LIMIT
                        {
                            issued(answer.unwrap());
                            windows.push((id, minter, owner.clone(), panel.clone()));
                        } else {
                            assert!(answer.is_err(), "seed {seed} step {step}");
                        }
                    }
                }
                3 if step % 7 == 0 => {
                    let id = format!("panel-{seed}-{step}");
                    provision_panel(&store, &id, at);
                    panel = Some(id);
                }
                4 if step % 5 == 0 => {
                    let id = format!("owner-{seed}-{step}");
                    store
                        .recover_owner(id.clone(), &["organization.manage"], at, None)
                        .unwrap();
                    owner = id;
                }
                _ => {
                    let open: Vec<_> = windows
                        .iter()
                        .map(|(id, ..)| id.clone())
                        .filter(|id| live(id))
                        .collect();
                    if !open.is_empty() {
                        store
                            .revoke_sync(RevokeCredentialRequest {
                                request_id: format!("revoke-{seed}-{step}"),
                                issuer_principal_id: "owner".into(),
                                credential_id: open[random.below(open.len())].clone(),
                                revoked_at: at,
                            })
                            .unwrap();
                    }
                }
            }
            let catalogue = if panel.is_some() {
                PANEL_PRINCIPAL
            } else {
                "owner"
            };
            assert!(live(&owner), "WindowNeverEndsOperator, seed {seed}");
            if let Some(panel) = &panel {
                assert!(live(panel), "WindowNeverEndsOperator, seed {seed}");
            }
            for (id, _, issued_owner, issued_panel) in &windows {
                if live(id) {
                    assert_eq!(
                        metadata(&store, id).principal_id,
                        catalogue,
                        "SameChatsAsDesktop, seed {seed}"
                    );
                    assert!(
                        issued_owner == &owner && issued_panel == &panel,
                        "OfflineIssueEndsWindows, seed {seed}"
                    );
                }
            }
        }
        drop(store);
        open_store(root.path().join("auth/credentials.v1.json")).unwrap();
    }
}
