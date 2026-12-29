use super::super::tests::{bootstrap, open_store, ready};
use super::*;
use nessa_auth::{
    application::{
        credential_admin::RevokeCredentialRequest,
        ports::{Clock, CredentialEvidence, CredentialVerifier},
    },
    domain::AudienceId,
};
use std::path::PathBuf;

const BEFORE: [&str; 1] = ["machines.read"];
const BEFORE_AS_ADMIN: [&str; 2] = ["machines.read", "machines.manage"];

struct At(u64);
impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1000
    }
}

type Issue = fn(
    &SignInStore,
    &str,
    String,
    String,
    Vec<String>,
    u64,
    Option<u64>,
) -> Result<IssueCredentialOutcome, LocalStoreError>;

fn started() -> (tempfile::TempDir, PathBuf, SignInStore) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = open_store(&path).unwrap();
    let mut request = bootstrap();
    request.expires_at = None;
    store.bootstrap(request).unwrap();
    (root, path, store)
}

fn secret(outcome: IssueCredentialOutcome) -> CredentialEvidence {
    let IssueCredentialOutcome::Issued { evidence, .. } = outcome else {
        panic!("a new credential was expected")
    };
    evidence
}

fn give(
    store: &SignInStore,
    issue: Issue,
    surface: &str,
    given: &[&str],
    ends: Option<u64>,
) -> CredentialEvidence {
    secret(
        issue(
            store,
            surface,
            format!("request-{surface}"),
            surface.into(),
            given.iter().map(|action| (*action).to_owned()).collect(),
            150,
            ends,
        )
        .unwrap(),
    )
}

fn holds(store: &SignInStore, id: &str) -> Vec<String> {
    let registry = store.registry().unwrap();
    let entry = registry
        .as_ref()
        .unwrap()
        .credentials
        .iter()
        .find(|entry| entry.metadata.id == id)
        .unwrap();
    let mut held: Vec<String> = entry
        .metadata
        .grants
        .iter()
        .map(|grant| grant.action.clone())
        .collect();
    held.sort();
    held
}

fn sorted(mut given: Vec<&str>) -> Vec<&str> {
    given.sort_unstable();
    given
}

fn updated(store: &SignInStore) -> Vec<String> {
    let mut ids: Vec<String> = store
        .give_new_permissions(160)
        .unwrap()
        .into_iter()
        .map(|update| update.credential_id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn spec_authz_010_an_updated_nessa_gives_its_own_credentials_what_is_new() {
    let (_root, path, store) = started();
    let panel = give(
        &store,
        SignInStore::provision_surface,
        PANEL_SURFACE,
        &BEFORE_AS_ADMIN,
        None,
    );
    give(
        &store,
        SignInStore::provision_surface,
        MCP_SURFACE,
        &BEFORE,
        None,
    );
    let window = secret(
        store
            .issue_window("window".into(), "owner-credential", &At(155), None)
            .unwrap(),
    );
    assert_eq!(
        updated(&store),
        [MCP_SURFACE, PANEL_SURFACE, "owner-credential", "window"]
    );
    drop(store);

    let store = open_store(&path).unwrap();
    assert_eq!(holds(&store, "owner-credential"), sorted(owner()));
    assert_eq!(holds(&store, PANEL_SURFACE), sorted(owner()));
    assert_eq!(holds(&store, "window"), sorted(owner()));
    assert_eq!(holds(&store, MCP_SURFACE), sorted(person_and(&[])));
    let audience = AudienceId::new("gateway-1").unwrap();
    for evidence in [&panel, &window] {
        assert!(ready(store.verify(evidence, &audience)).is_ok());
    }
    let revision = revision_of(&store);
    assert_eq!(updated(&store), Vec::<String>::new());
    assert_eq!(revision_of(&store), revision);
}

#[test]
fn spec_authz_010_each_change_is_recorded() {
    let (_root, _path, store) = started();
    give(
        &store,
        SignInStore::provision_surface,
        PANEL_SURFACE,
        &nessa_types::permissions::person_and(&nessa_types::permissions::MANAGE[1..]),
        None,
    );
    store.give_new_permissions(160).unwrap();
    let registry = store.registry().unwrap();
    let registry = registry.as_ref().unwrap();
    let update = registry
        .permission_updates
        .iter()
        .find(|update| update.credential_id == PANEL_SURFACE)
        .unwrap();
    assert_eq!(
        update,
        &StoredPermissionUpdate {
            revision: registry.revision,
            at: 160,
            cause: UpdateCause::GatewayStart,
            credential_id: PANEL_SURFACE.into(),
            added: vec![nessa_types::permissions::MANAGE[0].into()],
        }
    );
}

#[test]
fn spec_authz_010_what_a_person_chose_stays() {
    let (_root, path, store) = started();
    give(
        &store,
        SignInStore::provision_chosen_surface,
        PANEL_SURFACE,
        &BEFORE,
        None,
    );
    give(
        &store,
        SignInStore::provision_surface,
        "my-script",
        &["agents.read"],
        None,
    );
    store
        .issue_window("window".into(), "owner-credential", &At(155), None)
        .unwrap();
    drop(store);
    let store = open_store(&path).unwrap();
    assert_eq!(updated(&store), ["owner-credential"]);
    assert_eq!(holds(&store, PANEL_SURFACE), BEFORE);
    assert_eq!(holds(&store, "window"), BEFORE);
    assert_eq!(holds(&store, "my-script"), ["agents.read"]);
}

#[test]
fn spec_authz_010_a_browser_keeps_the_choice_after_the_window_ran_out() {
    let (_root, path, store) = started();
    give(
        &store,
        SignInStore::provision_chosen_surface,
        PANEL_SURFACE,
        &BEFORE,
        Some(158),
    );
    store
        .issue_window("window".into(), "owner-credential", &At(155), None)
        .unwrap();
    drop(store);
    let store = open_store(&path).unwrap();
    assert_eq!(updated(&store), ["owner-credential"]);
    assert_eq!(holds(&store, "window"), BEFORE);
}

#[test]
fn spec_authz_010_a_window_that_was_no_admin_stays_so() {
    let (_root, _path, store) = started();
    give(
        &store,
        SignInStore::provision_surface,
        PANEL_SURFACE,
        &BEFORE,
        None,
    );
    store
        .issue_window("window".into(), "owner-credential", &At(155), None)
        .unwrap();
    assert_eq!(updated(&store), ["owner-credential"]);
    assert_eq!(holds(&store, PANEL_SURFACE), BEFORE);
    assert_eq!(holds(&store, "window"), BEFORE);
}

#[test]
fn spec_authz_010_an_ended_one_stays_as_it_was() {
    let (_root, _path, store) = started();
    give(
        &store,
        SignInStore::provision_surface,
        PANEL_SURFACE,
        &BEFORE_AS_ADMIN,
        Some(155),
    );
    give(
        &store,
        SignInStore::provision_surface,
        MCP_SURFACE,
        &BEFORE,
        None,
    );
    store
        .revoke_sync(RevokeCredentialRequest {
            request_id: "revoke".into(),
            issuer_principal_id: "owner".into(),
            credential_id: MCP_SURFACE.into(),
            revoked_at: 158,
        })
        .unwrap();
    assert_eq!(updated(&store), ["owner-credential"]);
}

fn revision_of(store: &SignInStore) -> u64 {
    store.registry().unwrap().as_ref().unwrap().revision
}
