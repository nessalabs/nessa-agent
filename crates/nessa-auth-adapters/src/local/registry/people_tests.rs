use super::super::tests::{bootstrap, member_issue, open_store, ready};
use crate::local::LocalCredentialStore;

fn people_store(store: &LocalCredentialStore) -> PeopleStore {
    PeopleStore::new(Arc::clone(store.file()))
}
use super::*;
use nessa_auth::application::credential_admin::IssueCredentialRequest;
use nessa_auth::domain::{OrganizationId, PrincipalId};

fn organization() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn rename(
    store: &LocalCredentialStore,
    base: u64,
    person: &str,
    name: &str,
) -> Result<u64, PersonAdminError> {
    ready(people_store(&store).rename(PersonRenameRequest {
        organization: organization(),
        initiator: PrincipalId::new("owner").unwrap(),
        base_revision: base,
        person: PrincipalId::new(person).unwrap(),
        name: PersonName::new(name).unwrap(),
        at: 140,
    }))
}

fn names(store: &LocalCredentialStore) -> Vec<(String, Option<String>)> {
    let registry = store.registry().unwrap();
    registry
        .as_ref()
        .unwrap()
        .principals
        .iter()
        .map(|each| (each.id.clone(), each.display_name.clone()))
        .collect()
}

fn person_issue(request_id: &str, credential_id: &str) -> IssueCredentialRequest {
    let mut request = member_issue(request_id, credential_id);
    request.principal.kind = PrincipalKindDto::Human;
    request.principal.display_name = Some("Ada".into());
    request.principal.display_name = Some("Ada".into());
    request
}

fn opened(directory: &tempfile::TempDir) -> (LocalCredentialStore, u64) {
    let store = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    store
        .issue_sync(person_issue("reader", "reader-credential"))
        .unwrap();
    let revision = store.registry().unwrap().as_ref().unwrap().revision;
    (store, revision)
}

#[test]
fn a_rename_saves_once_and_a_second_from_the_same_revision_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    let saved = rename(&store, base, "reader", "Grace Hopper").unwrap();
    assert_eq!(saved, base + 1);
    assert_eq!(
        rename(&store, base, "reader", "Someone Else"),
        Err(PersonAdminError::RevisionConflict { revision: saved })
    );
    assert!(names(&store).contains(&("reader".into(), Some("Grace Hopper".into()))));
    let registry = store.registry().unwrap();
    let renames = &registry.as_ref().unwrap().person_renames;
    assert_eq!(renames.len(), 1);
    assert_eq!(renames[0].after, "Grace Hopper");
    assert_eq!(renames[0].revision, saved);
}

#[test]
fn a_rename_survives_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let saved = {
        let (store, base) = opened(&directory);
        rename(&store, base, "owner", "Ada Byron").unwrap()
    };
    let store = open_store(path).unwrap();
    assert_eq!(store.registry().unwrap().as_ref().unwrap().revision, saved);
    assert!(names(&store).contains(&("owner".into(), Some("Ada Byron".into()))));
}

#[test]
fn nobody_outside_the_organization_is_renamed() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    assert_eq!(
        rename(&store, base, "stranger", "Nobody"),
        Err(PersonAdminError::NotFound)
    );
}

#[test]
fn a_new_person_needs_a_name_and_a_second_issue_keeps_the_first() {
    let directory = tempfile::tempdir().unwrap();
    let (store, _) = opened(&directory);
    let mut unnamed = person_issue("writer", "writer-credential");
    unnamed.principal.id = "writer".into();
    unnamed.membership.id = "writer-membership".into();
    unnamed.membership.principal_id = "writer".into();
    unnamed.principal.display_name = None;
    assert!(matches!(
        store.issue_sync(unnamed),
        Err(LocalStoreError::NameRequired)
    ));
    let mut renamed = person_issue("reader-2", "reader-credential-2");
    renamed.principal.display_name = Some("Not Ada".into());
    assert!(matches!(
        store.issue_sync(renamed),
        Err(LocalStoreError::Conflict)
    ));
    let mut again = person_issue("reader-3", "reader-credential-3");
    again.principal.display_name = None;
    store.issue_sync(again).unwrap();
    assert!(names(&store).contains(&("reader".into(), Some("Ada".into()))));
}

#[test]
fn names_are_read_for_members_and_nobody_else() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    rename(&store, base, "reader", "Grace Hopper").unwrap();
    let people = ["reader", "outsider"].map(|id| PrincipalId::new(id).unwrap());
    let named = ready(people_store(&store).names(&organization(), &people)).unwrap();
    assert_eq!(
        named.into_iter().collect::<Vec<_>>(),
        vec![(people[0].clone(), PersonName::new("Grace Hopper").unwrap())]
    );
    let elsewhere = OrganizationId::new("org-2").unwrap();
    assert!(ready(people_store(&store).names(&elsewhere, &people)).unwrap().is_empty());
}
