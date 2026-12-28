use super::super::super::tests::{bootstrap, open_store, ready};
use super::*;

fn people_store(store: &crate::local::SignInStore) -> PeopleStore {
    PeopleStore::new(Arc::clone(store.file()))
}
use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::domain::MembershipRole;
use nessa_auth::{
    application::identity_verifier::Admission, application::identity_verifier::Admitted,
};

const ISSUER: &str = "https://idp.example";
const DAY: u64 = 24 * 60 * 60;

fn store(directory: &tempfile::TempDir) -> SignInStore {
    let store = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    store
}

fn act(at: u64) -> HostedAct {
    act_of(at, 1, MembershipSource::Roster)
}

fn act_of(at: u64, epoch: u64, source: MembershipSource) -> HostedAct {
    HostedAct {
        by: PrincipalId::new("owner").unwrap(),
        epoch,
        at,
        source,
    }
}

fn email(value: &str) -> NormalizedEmail {
    NormalizedEmail::parse(value).unwrap()
}

fn invite(
    store: &SignInStore,
    address: &str,
    role: ExternalRole,
    name: Option<&str>,
    at: u64,
) -> Result<InviteId, HostedPeopleError> {
    ready(HostedPeople::invite(
        &people_store(store),
        InviteRequest {
            email: email(address),
            role,
            display_name: name.map(|name| PersonName::new(name).unwrap()),
        },
        &act(at),
    ))
}

fn token(subject: &str, address: Option<&str>, name: Option<&str>) -> ExternalIdentity {
    ExternalIdentity {
        issuer: ISSUER.into(),
        subject: subject.into(),
        organization: "acme".into(),
        role: ExternalRole::Admin,
        profile: ExternalProfile {
            display_name: name.map(str::to_owned),
            email: address.map(str::to_owned),
        },
        issued_at: 100,
        expires_at: 400,
    }
}

fn sign_in(
    store: &SignInStore,
    who: &ExternalIdentity,
    at: u64,
) -> Result<CredentialId, AccessError> {
    sign_in_as(store, who, at, 1)
}

fn sign_in_as(
    store: &SignInStore,
    who: &ExternalIdentity,
    at: u64,
    epoch: u64,
) -> Result<CredentialId, AccessError> {
    let admission = Admission {
        epoch,
        source: MembershipSource::Roster,
        at,
        enterprise_person: None,
    };
    match ready(people_store(store).admit(who, &AudienceId::new("gateway-1").unwrap(), &admission))?
    {
        Admitted::Credential(credential) => Ok(credential),
        Admitted::Unlisted => panic!("only a listing answers unlisted"),
    }
}

fn membership(store: &SignInStore, credential: &CredentialId) -> Membership {
    ready(AccessReader::read(store, credential))
        .unwrap()
        .membership
}

fn name(store: &SignInStore, credential: &CredentialId) -> Option<String> {
    let member = membership(store, credential);
    ready(people_store(store).names(
        member.organization_id(),
        std::slice::from_ref(member.principal_id()),
    ))
    .unwrap()
    .remove(member.principal_id())
    .map(|name| name.as_str().to_owned())
}

fn external(store: &SignInStore) -> ExternalState {
    store.registry().unwrap().as_ref().unwrap().external.clone()
}

fn waiting(store: &SignInStore, at: u64) -> Vec<String> {
    ready(people_store(store).list_invites(&act(at)))
        .unwrap()
        .into_iter()
        .map(|invite| invite.email.as_str().to_owned())
        .collect()
}

#[test]
fn spec_idp_002_an_invite_lets_one_subject_in_once_with_the_invites_role_and_name() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    assert_eq!(
        sign_in(
            &store,
            &token("sub_1", Some("ada@example.com"), None),
            1_000
        ),
        Err(AccessError::InactiveMembership),
        "a token alone makes nobody a member"
    );
    invite(
        &store,
        " Ada@Example.com",
        ExternalRole::Member,
        Some("Ada Lovelace"),
        1_000,
    )
    .unwrap();
    assert_eq!(
        sign_in(
            &store,
            &token("sub_2", Some("eve@example.com"), None),
            1_001
        ),
        Err(AccessError::InactiveMembership)
    );
    assert_eq!(
        sign_in(&store, &token("sub_2", None, None), 1_001),
        Err(AccessError::InactiveMembership),
        "an email the rule did not accept matches no invite"
    );
    let ada = token("sub_1", Some("ada@example.com"), Some("Token Name"));
    let credential = sign_in(&store, &ada, 1_002).unwrap();
    let member = membership(&store, &credential);
    assert!(member.is_active());
    assert_eq!(
        member.role(),
        MembershipRole::Member,
        "the invite's role, never the token's"
    );
    assert_eq!(name(&store, &credential).as_deref(), Some("Ada Lovelace"));
    assert!(waiting(&store, 1_003).is_empty(), "the invite is used up");
    assert_eq!(
        sign_in(
            &store,
            &token("sub_3", Some("ada@example.com"), None),
            1_004
        ),
        Err(AccessError::InactiveMembership),
        "one invite lets one subject in"
    );
    assert_eq!(
        sign_in(&store, &token("sub_1", None, None), 1_005),
        Ok(credential),
        "afterwards the person is found by subject; their email no longer matters"
    );
    let change = external(&store).transitions.pop().unwrap();
    assert_eq!(change.before, None);
    assert_eq!(change.after, Standing::Member);
    assert_eq!(
        change.cause,
        ExternalCause::Invite {
            email: "ada@example.com".into()
        }
    );
    assert_eq!(
        change.initiator,
        ExternalInitiator::Principal { id: "owner".into() }
    );
    assert_eq!(change.at, 1_002);
}

#[test]
fn an_invite_lapses_after_fourteen_days_and_a_new_one_replaces_the_old() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let ada = token("sub_1", Some("ada@example.com"), None);
    assert_eq!(waiting(&store, 1_000 + 14 * DAY - 1).len(), 1);
    assert!(waiting(&store, 1_000 + 14 * DAY).is_empty());
    assert_eq!(
        sign_in(&store, &ada, 1_000 + 14 * DAY),
        Err(AccessError::InactiveMembership)
    );
    invite(&store, "ada@example.com", ExternalRole::Member, None, 2_000).unwrap();
    invite(&store, "ADA@example.com", ExternalRole::Admin, None, 3_000).unwrap();
    let invites = ready(people_store(&store).list_invites(&act(3_000))).unwrap();
    assert_eq!(invites.len(), 1, "unique per normalised email");
    assert_eq!(invites[0].role, ExternalRole::Admin);
    assert_eq!(invites[0].expires_at, Some(3_000 + INVITE_LIFETIME_SECONDS));
    assert_eq!(
        invites[0].invited_by,
        InvitedBy::Principal(PrincipalId::new("owner").unwrap())
    );
    let credential = sign_in(&store, &ada, 3_000 + 14 * DAY - 1).unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
}

#[test]
fn spec_idp_002_a_withdrawn_invite_lets_nobody_in() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let first = invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let again = invite(&store, "Ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    assert_ne!(first, again, "inviting an email again is a new invite");
    assert_eq!(
        ready(people_store(&store).withdraw(&first, &act(1_001))),
        Err(HostedPeopleError::NotFound),
        "the replaced invite is gone, and its id withdraws nothing"
    );
    assert_eq!(
        ready(people_store(&store).list_invites(&act(1_001))).unwrap()[0].id,
        again
    );
    ready(people_store(&store).withdraw(&again, &act(1_001))).unwrap();
    assert_eq!(
        sign_in(
            &store,
            &token("sub_1", Some("ada@example.com"), None),
            1_002
        ),
        Err(AccessError::InactiveMembership)
    );
}

fn second_admin(store: &SignInStore) -> PrincipalId {
    invite(store, "grace@example.com", ExternalRole::Admin, None, 900).unwrap();
    let grace = token("sub_grace", Some("grace@example.com"), None);
    let credential = sign_in(store, &grace, 901).unwrap();
    membership(store, &credential).principal_id().clone()
}

#[test]
fn spec_idp_010_the_only_admin_is_neither_removed_nor_made_a_member() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    invite(&store, "ada@example.com", ExternalRole::Admin, None, 1_000).unwrap();
    let ada = token("sub_1", Some("ada@example.com"), None);
    let credential = sign_in(&store, &ada, 1_001).unwrap();
    let person = membership(&store, &credential).principal_id().clone();
    let before = external(&store).transitions.len();
    assert_eq!(
        ready(people_store(&store).remove(&person, &act(1_002))),
        Err(HostedPeopleError::LastAdmin)
    );
    assert_eq!(
        ready(people_store(&store).set_role(&person, ExternalRole::Member, &act(1_003))),
        Err(HostedPeopleError::LastAdmin)
    );
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    assert_eq!(
        external(&store).transitions.len(),
        before,
        "a refused change leaves no record"
    );
}

#[test]
fn spec_idp_010_with_another_admin_either_one_may_go_but_not_both() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let grace = second_admin(&store);
    invite(&store, "ada@example.com", ExternalRole::Admin, None, 1_000).unwrap();
    let ada = token("sub_1", Some("ada@example.com"), None);
    let credential = sign_in(&store, &ada, 1_001).unwrap();
    let person = membership(&store, &credential).principal_id().clone();
    ready(people_store(&store).set_role(&person, ExternalRole::Member, &act(1_002))).unwrap();
    assert_eq!(
        ready(people_store(&store).remove(&grace, &act(1_003))),
        Err(HostedPeopleError::LastAdmin),
        "a removed or demoted admin does not count"
    );
    ready(people_store(&store).set_role(&person, ExternalRole::Admin, &act(1_004))).unwrap();
    ready(people_store(&store).remove(&grace, &act(1_005))).unwrap();
    assert_eq!(
        ready(people_store(&store).remove(&person, &act(1_006))),
        Err(HostedPeopleError::LastAdmin)
    );
}

#[test]
fn spec_idp_002_an_admin_removes_restores_and_changes_roles_with_evidence() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    second_admin(&store);
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let ada = token("sub_1", Some("ada@example.com"), None);
    let credential = sign_in(&store, &ada, 1_001).unwrap();
    let person = membership(&store, &credential).principal_id().clone();
    let stranger = PrincipalId::new("ext_principal_nobody").unwrap();
    assert_eq!(
        ready(people_store(&store).remove(&stranger, &act(1_002))),
        Err(HostedPeopleError::NotFound)
    );
    assert_eq!(
        ready(people_store(&store).restore(&person, ExternalRole::Member, &act(1_002))),
        Err(HostedPeopleError::Conflict),
        "only a removed person is restored"
    );
    ready(people_store(&store).set_role(&person, ExternalRole::Admin, &act(1_003))).unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    ready(people_store(&store).remove(&person, &act(1_004))).unwrap();
    assert!(!membership(&store, &credential).is_active());
    assert_eq!(
        sign_in(&store, &ada, 1_005),
        Err(AccessError::InactiveMembership),
        "a token alone never brings a removed person back"
    );
    assert_eq!(
        ready(people_store(&store).set_role(&person, ExternalRole::Admin, &act(1_005))),
        Err(HostedPeopleError::Conflict)
    );
    ready(people_store(&store).restore(&person, ExternalRole::Member, &act(1_006))).unwrap();
    let member = membership(&store, &credential);
    assert!(member.is_active());
    assert_eq!(member.role(), MembershipRole::Member);
    assert_eq!(sign_in(&store, &ada, 1_007), Ok(credential));
    let recorded: Vec<_> = external(&store)
        .transitions
        .into_iter()
        .skip(2)
        .map(|change| {
            (
                change.before,
                change.after,
                change.cause,
                change.initiator,
                change.at,
            )
        })
        .collect();
    let owner = || ExternalInitiator::Principal { id: "owner".into() };
    assert_eq!(
        recorded,
        vec![
            (
                Some(Standing::Member),
                Standing::Admin,
                ExternalCause::AdminAction,
                owner(),
                1_003
            ),
            (
                Some(Standing::Admin),
                Standing::Removed,
                ExternalCause::AdminAction,
                owner(),
                1_004
            ),
            (
                Some(Standing::Removed),
                Standing::Member,
                ExternalCause::AdminAction,
                owner(),
                1_006
            ),
        ]
    );
}

#[test]
fn a_removed_person_invited_again_keeps_their_principal_and_another_subject_is_a_new_person() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    second_admin(&store);
    invite(&store, "ada@example.com", ExternalRole::Admin, None, 1_000).unwrap();
    let ada = token("sub_1", Some("ada@example.com"), None);
    let credential = sign_in(&store, &ada, 1_001).unwrap();
    let person = membership(&store, &credential).principal_id().clone();
    ready(people_store(&store).remove(&person, &act(1_002))).unwrap();
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_003).unwrap();
    assert_eq!(sign_in(&store, &ada, 1_004), Ok(credential.clone()));
    let back = membership(&store, &credential);
    assert!(back.is_active());
    assert_eq!(back.role(), MembershipRole::Member, "the new invite's role");
    assert_eq!(back.principal_id(), &person);
    assert!(waiting(&store, 1_005).is_empty());

    ready(people_store(&store).remove(&person, &act(1_006))).unwrap();
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_007).unwrap();
    let other = sign_in(
        &store,
        &token("sub_2", Some("ada@example.com"), None),
        1_008,
    )
    .unwrap();
    assert_ne!(other, credential);
    assert_ne!(membership(&store, &other).principal_id(), &person);
    assert!(
        !membership(&store, &credential).is_active(),
        "an invite never hands one person's standing to another"
    );
}

#[test]
fn a_first_name_is_written_only_while_the_person_has_none() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let unnamed = sign_in(
        &store,
        &token("sub_1", Some("ada@example.com"), Some("bad\nname")),
        1_001,
    )
    .unwrap();
    assert_eq!(name(&store, &unnamed), None, "an invalid name is no name");
    sign_in(&store, &token("sub_1", None, Some(" Ada ")), 1_002).unwrap();
    assert_eq!(name(&store, &unnamed).as_deref(), Some("Ada"));
    let before = store.registry().unwrap().as_ref().unwrap().revision;
    sign_in(&store, &token("sub_1", None, Some("Eve")), 1_003).unwrap();
    assert_eq!(name(&store, &unnamed).as_deref(), Some("Ada"));
    assert_eq!(
        store.registry().unwrap().as_ref().unwrap().revision,
        before,
        "a sign-in that changes nothing writes nothing"
    );
    let rename = store
        .registry()
        .unwrap()
        .as_ref()
        .unwrap()
        .person_renames
        .last()
        .cloned()
        .unwrap();
    let serialized = serde_json::to_value(&rename).unwrap();
    assert_eq!(serialized["before"], serde_json::Value::Null);
    assert_eq!(serialized["after"], "Ada");
    assert_eq!(serialized["at"], 1_002);

    invite(&store, "bob@example.com", ExternalRole::Member, None, 1_004).unwrap();
    let provider_named = sign_in(
        &store,
        &token("sub_2", Some("bob@example.com"), Some("Bob Provider")),
        1_005,
    )
    .unwrap();
    assert_eq!(
        name(&store, &provider_named).as_deref(),
        Some("Bob Provider")
    );
}

#[test]
fn spec_idp_002_roster_operations_are_refused_for_another_source_and_below_the_fence() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let request = || InviteRequest {
        email: email("ada@example.com"),
        role: ExternalRole::Member,
        display_name: None,
    };
    for source in [
        MembershipSource::Feed,
        MembershipSource::Listing,
        MembershipSource::Token,
    ] {
        let other = act_of(1_000, 1, source);
        let person = PrincipalId::new("owner").unwrap();
        assert!(!people_store(&store).manages(source));
        assert_eq!(
            ready(HostedPeople::invite(
                &people_store(&store),
                request(),
                &other
            )),
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            ready(people_store(&store).withdraw(&InviteId::numbered(1), &other)),
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            ready(people_store(&store).remove(&person, &other)),
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            ready(people_store(&store).restore(&person, ExternalRole::Member, &other)),
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            ready(people_store(&store).set_role(&person, ExternalRole::Member, &other)),
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            ready(people_store(&store).list_invites(&other)),
            Err(HostedPeopleError::ManagedByProvider)
        );
    }
    assert!(external(&store).is_empty());
    assert!(people_store(&store).manages(MembershipSource::Roster));
    let newer = act_of(1_000, 2, MembershipSource::Roster);
    ready(HostedPeople::invite(
        &people_store(&store),
        request(),
        &newer,
    ))
    .unwrap();
    assert_eq!(
        ready(HostedPeople::invite(
            &people_store(&store),
            request(),
            &act(1_001)
        )),
        Err(HostedPeopleError::Deposed)
    );
    assert_eq!(
        ready(people_store(&store).withdraw(&InviteId::numbered(1), &act(1_001))),
        Err(HostedPeopleError::Deposed)
    );
    assert_eq!(
        sign_in_as(
            &store,
            &token("sub_1", Some("ada@example.com"), None),
            1_002,
            1
        ),
        Err(AccessError::Unavailable),
        "a deposed leader binds nobody"
    );
    assert_eq!(waiting(&store, 1_003).len(), 1, "the invite still waits");
    assert!(sign_in_as(
        &store,
        &token("sub_1", Some("ada@example.com"), None),
        1_004,
        2
    )
    .is_ok());
}

#[test]
fn spec_idp_002_the_first_admin_is_seeded_only_into_an_empty_roster() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let first = email("first@example.com");
    assert_eq!(
        ready(people_store(&store).seed_first_admin(&first, 1_000, 1)),
        Ok(true)
    );
    assert_eq!(
        ready(people_store(&store).seed_first_admin(&email("second@example.com"), 1_001, 1)),
        Ok(false),
        "an invite already waits"
    );
    let invites = ready(people_store(&store).list_invites(&act(1_002))).unwrap();
    assert_eq!(invites.len(), 1);
    assert_eq!(invites[0].email, first);
    assert_eq!(invites[0].role, ExternalRole::Admin);
    assert_eq!(invites[0].invited_by, InvitedBy::Deployment);
    assert_eq!(
        ready(people_store(&store).seed_first_admin(&first, 1_000 + 14 * DAY, 1)),
        Ok(true),
        "a lapsed seed is stored again at the next start"
    );
    let credential = sign_in(
        &store,
        &token("sub_1", Some("first@example.com"), None),
        1_001 + 14 * DAY,
    )
    .unwrap();
    assert_eq!(
        membership(&store, &credential).role(),
        MembershipRole::Admin
    );
    assert_eq!(
        external(&store).transitions[0].initiator,
        ExternalInitiator::Deployment
    );
    assert_eq!(
        ready(people_store(&store).seed_first_admin(&first, 2_000 + 14 * DAY, 1)),
        Ok(false),
        "a hosted person exists"
    );
    assert_eq!(
        ready(people_store(&store).seed_first_admin(&first, 2_000 + 14 * DAY, 0)),
        Err(HostedPeopleError::Deposed)
    );
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert!(membership(&reopened, &credential).is_active());
}

#[test]
fn spec_idp_007_a_provider_request_is_kept_with_who_asked_and_only_under_a_listing() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let remove = ProviderRequest::Remove {
        subject: "sub-1".into(),
    };
    for source in [
        MembershipSource::Feed,
        MembershipSource::Roster,
        MembershipSource::Token,
    ] {
        assert_eq!(
            ready(people_store(&store).record(ISSUER, &remove, &act_of(1_000, 1, source))),
            Err(HostedPeopleError::ManagedByProvider)
        );
    }
    assert!(external(&store).is_empty());

    let listing = act_of(1_000, 2, MembershipSource::Listing);
    ready(people_store(&store).record(ISSUER, &remove, &listing)).unwrap();
    let invite = ProviderRequest::Invite {
        email: email("ada@example.com"),
        role: ExternalRole::Admin,
    };
    ready(people_store(&store).record(ISSUER, &invite, &listing)).unwrap();
    let kept = external(&store).provider_requests;
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].sequence, 1);
    assert_eq!(kept[0].issuer, ISSUER);
    assert_eq!(
        kept[0].asked,
        AskedOfProvider::Remove {
            subject: "sub-1".into()
        }
    );
    assert_eq!(
        kept[0].initiator,
        ExternalInitiator::Principal { id: "owner".into() }
    );
    assert_eq!(kept[0].at, 1_000);
    assert_eq!(kept[1].sequence, 2);
    assert_eq!(
        kept[1].asked,
        AskedOfProvider::Invite {
            email: "ada@example.com".into(),
            role: InvitedRole::Admin
        }
    );
    assert!(kept[0].revision < kept[1].revision);

    assert_eq!(
        ready(people_store(&store).record(
            ISSUER,
            &remove,
            &act_of(1_001, 1, MembershipSource::Listing)
        )),
        Err(HostedPeopleError::Deposed)
    );
    assert_eq!(external(&store).provider_requests.len(), 2);
}

#[test]
fn spec_idp_007_the_newest_provider_requests_are_kept() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let listing = act_of(1_000, 1, MembershipSource::Listing);
    for number in 0..KEPT_PROVIDER_REQUESTS + 2 {
        let request = ProviderRequest::Remove {
            subject: format!("sub-{number}"),
        };
        ready(people_store(&store).record(ISSUER, &request, &listing)).unwrap();
    }
    let kept = external(&store).provider_requests;
    assert_eq!(kept.len(), KEPT_PROVIDER_REQUESTS);
    assert_eq!(kept[0].sequence, 3);
    assert_eq!(
        kept.last().unwrap().sequence,
        KEPT_PROVIDER_REQUESTS as u64 + 2
    );
}

#[test]
fn spec_idp_006_a_principal_resolves_to_the_subject_its_row_holds() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let credential = sign_in(
        &store,
        &token("sub-ada", Some("ada@example.com"), None),
        1_001,
    )
    .unwrap();
    let person = membership(&store, &credential).principal_id().clone();
    assert_eq!(
        ready(people_store(&store).subject_of(&person)),
        Ok(HostedSubject {
            issuer: ISSUER.into(),
            subject: "sub-ada".into()
        })
    );
    assert_eq!(
        ready(people_store(&store).subject_of(&PrincipalId::new("owner").unwrap())),
        Err(HostedPeopleError::NotFound)
    );
}

fn invite_evidence(store: &SignInStore) -> Vec<(String, InviteChange, ExternalInitiator, u64)> {
    external(store)
        .invite_transitions
        .iter()
        .map(|each| {
            (
                each.invite_id.clone(),
                each.change.clone(),
                each.initiator.clone(),
                each.at,
            )
        })
        .collect()
}

#[test]
fn spec_idp_002_every_end_of_an_invite_is_kept_with_who_and_when() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(&directory);
    let owner = || ExternalInitiator::Principal { id: "owner".into() };
    let first = invite(&store, "ada@example.com", ExternalRole::Member, None, 1_000).unwrap();
    let second = invite(&store, "ada@example.com", ExternalRole::Admin, None, 1_010).unwrap();
    let other = invite(&store, "bob@example.com", ExternalRole::Member, None, 1_020).unwrap();
    ready(people_store(&store).withdraw(&other, &act(1_030))).unwrap();
    let ada = token("sub_ada", Some("ada@example.com"), None);
    sign_in(&store, &ada, 1_040).unwrap();
    let lapsing = invite(&store, "cy@example.com", ExternalRole::Member, None, 1_050).unwrap();
    let late = 1_050 + 14 * DAY;
    let after = invite(&store, "dee@example.com", ExternalRole::Member, None, late).unwrap();

    let id = |invite: &InviteId| invite.as_str().to_owned();
    let (principal, _, _) = ids(ISSUER, "sub_ada");
    let expected = vec![
        (id(&first), InviteChange::Issued, owner(), 1_000),
        (
            id(&first),
            InviteChange::Replaced { by: id(&second) },
            owner(),
            1_010,
        ),
        (id(&second), InviteChange::Issued, owner(), 1_010),
        (id(&other), InviteChange::Issued, owner(), 1_020),
        (id(&other), InviteChange::Withdrawn, owner(), 1_030),
        (
            id(&second),
            InviteChange::Used {
                issuer: ISSUER.into(),
                subject: "sub_ada".into(),
            },
            ExternalInitiator::Principal { id: principal },
            1_040,
        ),
        (id(&lapsing), InviteChange::Issued, owner(), 1_050),
        (
            id(&lapsing),
            InviteChange::Lapsed,
            ExternalInitiator::Deployment,
            late,
        ),
        (id(&after), InviteChange::Issued, owner(), late),
    ];
    assert_eq!(invite_evidence(&store), expected);
    let sequences: Vec<u64> = external(&store)
        .invite_transitions
        .iter()
        .map(|each| each.sequence)
        .collect();
    assert_eq!(sequences, (1..=9).collect::<Vec<u64>>());
    drop(store);
    let reopened = open_store(directory.path().join("auth/credentials.v1.json")).unwrap();
    assert_eq!(invite_evidence(&reopened), expected);
}
