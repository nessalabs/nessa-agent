use super::super::tests::{bootstrap, member_issue, open_store, ready};
use super::*;
use crate::application::credential_admin::IssueCredentialRequest;
use crate::application::dto::PrincipalKindDto;
use crate::domain::PrincipalId;

const HIDDEN: OrganizationRule = OrganizationRule {
    directory: DirectoryListing::Hidden,
    sharing_out: true,
    sharing_in: false,
};

fn organization() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn set(
    store: &LocalCredentialStore,
    initiator: &str,
    base: u64,
    rule: Option<OrganizationRule>,
) -> Result<u64, RuleChangeError> {
    ready(store.set_rule(RuleChangeRequest {
        organization: organization(),
        initiator: PrincipalId::new(initiator).unwrap(),
        base_revision: base,
        rule,
        at: 150,
    }))
}

fn person_issue(request_id: &str, credential_id: &str) -> IssueCredentialRequest {
    let mut request = member_issue(request_id, credential_id);
    request.principal.kind = PrincipalKindDto::Human;
    request.principal.display_name = Some("Grace".into());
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

fn snapshot(store: &LocalCredentialStore) -> OrganizationSnapshot {
    ready(store.snapshot(&organization())).unwrap()
}

#[test]
fn a_rule_saves_with_its_evidence_and_a_second_from_the_same_revision_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    let saved = set(&store, "owner", base, Some(HIDDEN)).unwrap();
    assert_eq!(saved, base + 1);
    assert_eq!(
        set(&store, "owner", base, None),
        Err(RuleChangeError::RevisionConflict { revision: saved })
    );
    let read = snapshot(&store);
    assert_eq!(read.revision, saved);
    assert_eq!(read.rule, Some(HIDDEN));
    let registry = store.registry().unwrap();
    let transitions = &registry.as_ref().unwrap().org_rule_transitions;
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].before, None);
    assert_eq!(transitions[0].after, Some(StoredRule::of(HIDDEN)));
    assert_eq!(transitions[0].revision, saved);
    assert_eq!(
        transitions[0].initiator,
        InitiatorDto::Principal { id: "owner".into() }
    );
}

#[test]
fn clearing_the_rule_follows_the_enterprise_default_and_survives_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let cleared = {
        let (store, base) = opened(&directory);
        let saved = set(&store, "owner", base, Some(HIDDEN)).unwrap();
        set(&store, "owner", saved, None).unwrap()
    };
    let store = open_store(path).unwrap();
    let read = snapshot(&store);
    assert_eq!(read.revision, cleared);
    assert_eq!(read.rule, None);
    let registry = store.registry().unwrap();
    let transitions = &registry.as_ref().unwrap().org_rule_transitions;
    assert_eq!(transitions.len(), 2);
    assert_eq!(transitions[1].before, Some(StoredRule::of(HIDDEN)));
    assert_eq!(transitions[1].after, None);
}

#[test]
fn the_same_rule_again_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    let saved = set(&store, "owner", base, Some(HIDDEN)).unwrap();
    assert_eq!(set(&store, "owner", saved, Some(HIDDEN)), Ok(saved));
    assert_eq!(snapshot(&store).revision, saved);
}

#[test]
fn someone_outside_the_organization_cannot_set_its_rule() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    assert_eq!(
        set(&store, "stranger", base, Some(HIDDEN)),
        Err(RuleChangeError::NotMember)
    );
    assert_eq!(snapshot(&store).revision, base);
}

#[test]
fn the_snapshot_lists_each_person_once_with_role_name_and_teams() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    let read = snapshot(&store);
    assert_eq!(read.revision, base);
    let owner = read
        .people
        .iter()
        .find(|person| person.principal.as_str() == "owner")
        .unwrap();
    let reader = read
        .people
        .iter()
        .find(|person| person.principal.as_str() == "reader")
        .unwrap();
    assert!(owner.admin);
    assert!(!reader.admin);
    assert_eq!(
        reader.name.as_ref().map(|name| name.as_str()),
        Some("Grace")
    );
    assert_eq!(reader.external_subject, None);
    assert_eq!(read.people.len(), 2);
    assert_eq!(read.teams.len(), 1);
    assert_eq!(read.teams[0].members.len(), 2);
}

#[test]
fn a_rule_history_that_does_not_end_at_the_rule_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    set(&store, "owner", base, Some(HIDDEN)).unwrap();
    let mut registry = store.registry().unwrap().clone().unwrap();
    assert_eq!(validate_org_rules(&registry), Ok(()));
    registry.org_rules.clear();
    assert_eq!(
        validate_org_rules(&registry),
        Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::OrganizationRules
        ))
    );
}
