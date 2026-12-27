use super::super::tests::{bootstrap, member_issue, open_store, ready};
use crate::local::LocalCredentialStore;

fn orgs(store: &LocalCredentialStore) -> OrganizationStore {
    OrganizationStore::new(Arc::clone(store.file()))
}
use super::*;
use nessa_auth::application::credential_admin::IssueCredentialRequest;
use nessa_auth::application::dto::PrincipalKindDto;
use nessa_auth::domain::PrincipalId;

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
    ready(orgs(store).set_rule(RuleChangeRequest {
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
    ready(orgs(store).snapshot(&organization())).unwrap()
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
fn a_cleared_rule_is_kept_as_none_with_its_history_across_reopening() {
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
    assert_eq!(reader.sign_in, None);
    assert_eq!(read.people.len(), 2);
    assert_eq!(read.teams.len(), 1);
    assert_eq!(read.teams[0].members.len(), 2);
}

fn broken(registry: &Registry) -> bool {
    validate_org_rules(registry)
        == Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::OrganizationRules,
        ))
}

#[test]
fn every_broken_rule_history_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let (store, base) = opened(&directory);
    let saved = set(&store, "owner", base, Some(HIDDEN)).unwrap();
    set(&store, "owner", saved, None).unwrap();
    let held = store.registry().unwrap().clone().unwrap();
    assert!(!broken(&held));
    let mut swapped = held.clone();
    swapped.org_rule_transitions.swap(0, 1);
    assert!(broken(&swapped), "transitions out of order");
    let mut same = held.clone();
    same.org_rule_transitions[1].before = None;
    assert!(broken(&same), "a transition that changes nothing");
    let mut unchained = held.clone();
    unchained.org_rule_transitions.remove(0);
    unchained.org_rule_transitions[0].before = None;
    unchained.org_rule_transitions[0].after = Some(StoredRule::of(HIDDEN));
    assert!(broken(&unchained), "the history does not end at the rule");
    let mut stranger = held.clone();
    stranger.org_rule_transitions[0].organization_id = "org-gone".into();
    assert!(
        broken(&stranger),
        "a transition for an organization that is not here"
    );
    let mut unrecorded = held.clone();
    unrecorded.org_rule_transitions.clear();
    unrecorded.org_rules.push(StoredOrgRule {
        organization_id: "org-1".into(),
        rule: StoredRule::of(HIDDEN),
    });
    assert!(broken(&unrecorded), "a rule nobody is recorded as setting");
}

#[test]
fn trimming_keeps_who_set_each_live_rule() {
    let mut transitions: Vec<StoredRuleTransition> = (0..=KEPT_RULE_TRANSITIONS as u64)
        .map(|index| StoredRuleTransition {
            sequence: index + 1,
            revision: index + 1,
            organization_id: if index == 0 { "org-a" } else { "org-b" }.into(),
            before: None,
            after: Some(StoredRule::of(HIDDEN)),
            initiator: InitiatorDto::Principal { id: "owner".into() },
            at: 1,
        })
        .collect();
    let live = BTreeSet::from(["org-a".to_owned(), "org-b".to_owned()]);
    assert_eq!(trim_transitions(&mut transitions, &live), Ok(()));
    assert_eq!(transitions.len(), KEPT_RULE_TRANSITIONS);
    assert_eq!(transitions[0].organization_id, "org-a");
}

#[test]
fn trimming_refuses_rather_than_lose_who_set_a_live_rule() {
    let mut transitions: Vec<StoredRuleTransition> = (0..=KEPT_RULE_TRANSITIONS as u64)
        .map(|index| StoredRuleTransition {
            sequence: index + 1,
            revision: index + 1,
            organization_id: format!("org-{index}"),
            before: None,
            after: Some(StoredRule::of(HIDDEN)),
            initiator: InitiatorDto::Principal { id: "owner".into() },
            at: 1,
        })
        .collect();
    let live: BTreeSet<String> = transitions
        .iter()
        .map(|transition| transition.organization_id.clone())
        .collect();
    assert_eq!(
        trim_transitions(&mut transitions.clone(), &live),
        Err(RuleChangeError::Capacity)
    );
    let mut cleared = live.clone();
    cleared.remove("org-3");
    assert_eq!(trim_transitions(&mut transitions, &cleared), Ok(()));
    assert!(transitions
        .iter()
        .all(|kept| kept.organization_id != "org-3"));
}

#[test]
fn a_leave_request_is_recorded_with_who_asked() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth/credentials.v1.json");
    let noted = {
        let (store, base) = opened(&directory);
        let request = |initiator: &str| LeaveRequest {
            organization: organization(),
            initiator: PrincipalId::new(initiator).unwrap(),
            at: 160,
        };
        assert_eq!(
            ready(orgs(&store).note_leave(request("stranger"))),
            Err(RuleChangeError::NotMember)
        );
        let noted = ready(orgs(&store).note_leave(request("owner"))).unwrap();
        assert_eq!(noted, base + 1);
        let settled = ready(orgs(&store).settle_leave(
            &organization(),
            noted,
            LeaveOutcome::Refused("enterprise_of_one".into()),
        ))
        .unwrap();
        assert_eq!(
            ready(orgs(&store).settle_leave(&organization(), noted, LeaveOutcome::Leaving)),
            Ok(settled),
            "an outcome is recorded once"
        );
        settled
    };
    let store = open_store(path).unwrap();
    let registry = store.registry().unwrap();
    let held = registry.as_ref().unwrap();
    assert_eq!(held.revision, noted);
    assert_eq!(held.enterprise_leave_requests.len(), 1);
    assert_eq!(
        held.enterprise_leave_requests[0].outcome,
        Some(StoredLeaveOutcome::Refused {
            code: "enterprise_of_one".into()
        })
    );
    assert_eq!(
        held.enterprise_leave_requests[0].initiator,
        InitiatorDto::Principal { id: "owner".into() }
    );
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

#[test]
fn an_evicted_leave_request_cannot_be_settled() {
    let directory = tempfile::tempdir().unwrap();
    let (store, _) = opened(&directory);
    let request = || LeaveRequest {
        organization: organization(),
        initiator: PrincipalId::new("owner").unwrap(),
        at: 160,
    };
    let first = ready(orgs(&store).note_leave(request())).unwrap();
    for _ in 0..KEPT_LEAVE_REQUESTS {
        ready(orgs(&store).note_leave(request())).unwrap();
    }
    assert_eq!(
        ready(orgs(&store).settle_leave(&organization(), first, LeaveOutcome::Leaving)),
        Err(RuleChangeError::Capacity),
        "an outcome whose request was trimmed away is a recording failure"
    );
}
