use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use nessa_auth::application::hosted_people::{
    HostedAct, HostedPeople, HostedPeopleError, InviteId, InviteRequest, InvitedBy, WaitingInvite,
};
use nessa_auth::application::identity_verifier::{ExternalRole, MembershipSource};
use nessa_auth::application::people_admin::{PersonAdmin, PersonAdminError, PersonRenameRequest};
use nessa_auth::application::ports::{Clock, PortFuture};
use nessa_auth::domain::{NormalizedEmail, OrganizationId, PersonName, PrincipalId};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_people::{PeopleArea, Roster};
use nessa_product_values::{ErrorCode, Method, SharedRefusal};
use nessa_protocol::product::generated::{MembershipSource as WireSource, ProductMethod};
use nessa_protocol::product::methods::{
    PersonInvite, PersonInviteError, PersonInvites, PersonMembership, PersonRemove, PersonRename,
    PersonRenameError, PersonRestore, PersonSetRole, PersonWithdrawInvite,
};
use serde_json::{json, Value};

#[derive(Default)]
struct Names {
    fails: Option<PersonAdminError>,
    renamed: Mutex<Vec<PersonRenameRequest>>,
}

impl PersonAdmin for Names {
    fn rename<'a>(&'a self, request: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async move {
            let revision = request.base_revision + 1;
            self.renamed.lock().unwrap().push(request);
            self.fails.map_or(Ok(revision), Err)
        })
    }

    fn names<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }
}

#[derive(Default)]
struct Pool {
    fails: Option<HostedPeopleError>,
    waiting: Vec<WaitingInvite>,
    asked: Mutex<Vec<(String, HostedAct)>>,
}

impl Pool {
    fn told(&self, asked: String, act: &HostedAct) -> Result<(), HostedPeopleError> {
        self.asked.lock().unwrap().push((asked, act.clone()));
        self.fails.map_or(Ok(()), Err)
    }
}

impl HostedPeople for Pool {
    fn manages(&self, source: MembershipSource) -> bool {
        source == MembershipSource::Roster
    }

    fn invite<'a>(
        &'a self,
        request: InviteRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, InviteId, HostedPeopleError> {
        Box::pin(async move {
            let name = request.display_name.map(|name| name.as_str().to_owned());
            let asked = format!("invite {} {name:?}", request.email.as_str());
            self.told(format!("{asked} {:?}", request.role), act)?;
            Ok(InviteId::numbered(7))
        })
    }

    fn withdraw<'a>(
        &'a self,
        invite: &'a InviteId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.told(format!("withdraw {}", invite.as_str()), act) })
    }

    fn remove<'a>(
        &'a self,
        person: &'a PrincipalId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.told(format!("remove {}", person.as_str()), act) })
    }

    fn restore<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.told(format!("restore {} {role:?}", person.as_str()), act) })
    }

    fn set_role<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.told(format!("set role {} {role:?}", person.as_str()), act) })
    }

    fn list_invites<'a>(
        &'a self,
        act: &'a HostedAct,
    ) -> PortFuture<'a, Vec<WaitingInvite>, HostedPeopleError> {
        Box::pin(async move {
            self.told("invites".to_owned(), act)?;
            Ok(self.waiting.clone())
        })
    }

    fn seed_first_admin<'a>(
        &'a self,
        _: &'a NormalizedEmail,
        _: u64,
        _: u64,
    ) -> PortFuture<'a, bool, HostedPeopleError> {
        Box::pin(async { Ok(false) })
    }
}

struct At(u64);

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1_000
    }
}

fn area(names: &Arc<Names>, roster: Option<(&Arc<Pool>, MembershipSource)>) -> PeopleArea {
    PeopleArea {
        names: names.clone(),
        roster: roster.map(|(pool, source)| Roster {
            people: pool.clone(),
            source,
            epoch: 3,
        }),
        clock: Arc::new(At(50)),
    }
}

fn of(pool: &Arc<Pool>) -> PeopleArea {
    area(&Arc::default(), Some((pool, MembershipSource::Roster)))
}

async fn ask<M: Method>(area: &PeopleArea, params: Value) -> Result<M::Answer, Refused<M::Error>>
where
    PeopleArea: Handle<M>,
{
    let caller = owner(person("ada", "acme"));
    area.handle(&caller, serde_json::from_value(params).unwrap())
        .await
}

fn told<E: ErrorCode>(refused: Refused<E>) -> (bool, &'static str) {
    match refused {
        Refused::Because(error) => (true, error.code()),
        Refused::Shared(shared) => (true, shared.code()),
        Refused::Unknown(error) => (false, error.code()),
        Refused::UnknownShared(shared) => (false, shared.code()),
    }
}

async fn code_of<M: Method>(area: &PeopleArea, params: Value) -> Option<(bool, &'static str)>
where
    PeopleArea: Handle<M>,
{
    ask::<M>(area, params).await.err().map(told)
}

async fn each_change(area: &PeopleArea) -> [Option<(bool, &'static str)>; 5] {
    let person = || json!({ "principalId": "ben" });
    let with_role = || json!({ "principalId": "ben", "role": "admin" });
    let email = json!({ "email": "ben@example.com", "role": "member" });
    [
        code_of::<PersonInvite>(area, email).await,
        code_of::<PersonWithdrawInvite>(area, json!({ "inviteId": "inv_1" })).await,
        code_of::<PersonRemove>(area, person()).await,
        code_of::<PersonRestore>(area, with_role()).await,
        code_of::<PersonSetRole>(area, with_role()).await,
    ]
}

#[test]
fn every_person_method_has_its_handler() {
    let routes = area(&Arc::default(), None).routes();
    for method in ProductMethod::ALL {
        let name = method.as_str();
        assert_eq!(routes.answers(name), name.starts_with("person."), "{name}");
    }
}

#[tokio::test]
async fn a_rename_reaches_the_registry_as_its_caller_asked_it() {
    let names = Arc::new(Names::default());
    let area = area(&names, None);
    let params = json!({ "revision": 4, "principalId": "ben", "displayName": "Ben K" });
    let renamed = ask::<PersonRename>(&area, params).await.unwrap();
    assert_eq!(renamed.revision, 5);
    let asked = names.renamed.lock().unwrap().pop().unwrap();
    assert_eq!(
        asked,
        PersonRenameRequest {
            organization: OrganizationId::new("acme").unwrap(),
            initiator: PrincipalId::new("ada").unwrap(),
            base_revision: 4,
            person: PrincipalId::new("ben").unwrap(),
            name: PersonName::new("Ben K").unwrap(),
            at: 50,
        }
    );
    for params in [
        json!({ "revision": 4, "principalId": "", "displayName": "Ben K" }),
        json!({ "revision": 4, "principalId": "ben", "displayName": " Ben" }),
    ] {
        assert_eq!(
            ask::<PersonRename>(&area, params).await.err(),
            Some(Refused::Shared(SharedRefusal::InvalidRequest))
        );
    }
    assert!(names.renamed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_refused_rename_says_why_and_whether_it_may_have_happened() {
    for (fails, refused) in [
        (
            PersonAdminError::NotFound,
            Refused::Because(PersonRenameError::PersonNotFound),
        ),
        (
            PersonAdminError::Capacity,
            Refused::Because(PersonRenameError::PersonCapacity),
        ),
        (
            PersonAdminError::RevisionConflict { revision: 9 },
            Refused::Shared(SharedRefusal::RevisionMoved { revision: 9 }),
        ),
        (
            PersonAdminError::Unavailable,
            Refused::Unknown(PersonRenameError::PersonStoreUnavailable),
        ),
    ] {
        let names = Arc::new(Names {
            fails: Some(fails),
            ..Names::default()
        });
        let params = json!({ "revision": 4, "principalId": "ben", "displayName": "Ben" });
        let answer = ask::<PersonRename>(&area(&names, None), params).await;
        assert_eq!(answer.err(), Some(refused));
    }
}

#[tokio::test]
async fn each_change_reaches_the_roster_as_its_caller_asked_it() {
    let pool = Arc::new(Pool::default());
    let area = of(&pool);
    assert_eq!(each_change(&area).await, [None; 5]);
    let named = json!({ "email": " Eve@Example.COM ", "role": "admin", "displayName": "Eve" });
    let invited = ask::<PersonInvite>(&area, named).await.unwrap();
    assert_eq!(invited.invite_id, "inv_7");
    let asked = pool.asked.lock().unwrap();
    let words: Vec<_> = asked.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(
        words,
        [
            "invite ben@example.com None Member",
            "withdraw inv_1",
            "remove ben",
            "restore ben Admin",
            "set role ben Admin",
            "invite eve@example.com Some(\"Eve\") Admin",
        ]
    );
    let act = HostedAct {
        by: PrincipalId::new("ada").unwrap(),
        epoch: 3,
        at: 50,
        source: MembershipSource::Roster,
    };
    assert!(asked.iter().all(|(_, by)| *by == act));
}

#[tokio::test]
async fn each_refusal_of_the_roster_has_its_code_and_says_whether_the_change_may_have_happened() {
    let store = (false, "person_store_unavailable");
    let conflict = (true, "person_standing_conflict");
    let gone = (true, "person_not_found");
    let last = (true, "person_last_admin");
    for (fails, codes) in [
        (
            HostedPeopleError::ManagedByProvider,
            [(true, "membership_managed_by_provider"); 5],
        ),
        (HostedPeopleError::Invalid, [(true, "invalid_request"); 5]),
        (HostedPeopleError::Capacity, [(true, "person_capacity"); 5]),
        (HostedPeopleError::Conflict, [conflict; 5]),
        (
            HostedPeopleError::Deposed,
            [(true, "person_store_unavailable"); 5],
        ),
        (HostedPeopleError::Unavailable, [store; 5]),
        (
            HostedPeopleError::NotFound,
            [store, (true, "invite_not_found"), gone, gone, gone],
        ),
        (
            HostedPeopleError::LastAdmin,
            [store, store, last, store, last],
        ),
    ] {
        let pool = Arc::new(Pool {
            fails: Some(fails),
            ..Pool::default()
        });
        assert_eq!(each_change(&of(&pool)).await, codes.map(Some), "{fails:?}");
    }
}

#[tokio::test]
async fn a_malformed_change_never_reaches_the_roster() {
    let pool = Arc::new(Pool::default());
    let area = of(&pool);
    let invalid = Some((true, "invalid_request"));
    for params in [
        json!({ "email": "ben", "role": "member" }),
        json!({ "email": "ben@example.com", "role": "member", "displayName": " Ben" }),
    ] {
        assert_eq!(code_of::<PersonInvite>(&area, params).await, invalid);
    }
    let invite = json!({ "inviteId": "inv_01" });
    assert_eq!(
        code_of::<PersonWithdrawInvite>(&area, invite).await,
        invalid
    );
    let after = json!({ "after": "invite" });
    assert_eq!(code_of::<PersonInvites>(&area, after).await, invalid);
    let nobody = json!({ "principalId": "" });
    assert_eq!(code_of::<PersonRemove>(&area, nobody).await, invalid);
    let nobody = || json!({ "principalId": "", "role": "member" });
    assert_eq!(code_of::<PersonRestore>(&area, nobody()).await, invalid);
    assert_eq!(code_of::<PersonSetRole>(&area, nobody()).await, invalid);
    assert!(pool.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn without_a_roster_people_are_managed_elsewhere() {
    let area = area(&Arc::default(), None);
    let elsewhere = Some((true, "membership_managed_by_provider"));
    assert_eq!(each_change(&area).await, [elsewhere; 5]);
    assert_eq!(code_of::<PersonInvites>(&area, json!({})).await, elsewhere);
    let membership = ask::<PersonMembership>(&area, json!({})).await.unwrap();
    assert_eq!((membership.source, membership.managed), (None, false));
}

#[tokio::test]
async fn membership_says_where_people_come_from_and_whether_they_are_managed_here() {
    let pool = Arc::new(Pool::default());
    for (source, wire, managed) in [
        (MembershipSource::Feed, WireSource::Feed, false),
        (MembershipSource::Listing, WireSource::Listing, false),
        (MembershipSource::Roster, WireSource::Roster, true),
        (MembershipSource::Token, WireSource::Token, false),
    ] {
        let area = area(&Arc::default(), Some((&pool, source)));
        let membership = ask::<PersonMembership>(&area, json!({})).await.unwrap();
        assert_eq!(
            (membership.source, membership.managed),
            (Some(wire), managed)
        );
    }
}

#[tokio::test]
async fn waiting_invites_are_read_in_order_a_page_at_a_time() {
    let invite = |number| WaitingInvite {
        id: InviteId::numbered(number),
        email: NormalizedEmail::parse("ben@example.com").unwrap(),
        role: ExternalRole::Admin,
        display_name: Some(PersonName::new("Ben").unwrap()),
        invited_by: match number {
            1 => InvitedBy::Principal(PrincipalId::new("ada").unwrap()),
            2 => InvitedBy::Provider,
            _ => InvitedBy::Deployment,
        },
        at: 40,
        expires_at: Some(90),
    };
    let pool = Arc::new(Pool {
        waiting: (1..=33).rev().map(invite).collect(),
        ..Pool::default()
    });
    let area = of(&pool);
    let first = ask::<PersonInvites>(&area, json!({})).await.unwrap();
    assert_eq!(
        serde_json::to_value(&first.invites[..2]).unwrap(),
        json!([
            {
                "inviteId": "inv_1", "email": "ben@example.com", "role": "admin",
                "displayName": "Ben", "invitedBy": "ada", "invitedAt": 40, "expiresAt": 90,
            },
            {
                "inviteId": "inv_2", "email": "ben@example.com", "role": "admin",
                "displayName": "Ben", "invitedAt": 40, "expiresAt": 90,
            },
        ])
    );
    assert_eq!(first.invites.len(), 32);
    assert_eq!(first.next.as_deref(), Some("inv_32"));
    let next = json!({ "after": first.next });
    let last = ask::<PersonInvites>(&area, next).await.unwrap();
    let ids: Vec<_> = last
        .invites
        .iter()
        .map(|each| each.invite_id.as_str())
        .collect();
    assert_eq!((ids, last.next), (vec!["inv_33"], None));
}

#[tokio::test]
async fn unread_invites_are_refused() {
    for (fails, code) in [
        (HostedPeopleError::Unavailable, "person_store_unavailable"),
        (HostedPeopleError::Deposed, "person_store_unavailable"),
        (
            HostedPeopleError::ManagedByProvider,
            "membership_managed_by_provider",
        ),
    ] {
        let pool = Arc::new(Pool {
            fails: Some(fails),
            ..Pool::default()
        });
        let refused = code_of::<PersonInvites>(&of(&pool), json!({})).await;
        assert_eq!(refused.map(|(_, code)| code), Some(code));
    }
}

#[tokio::test]
async fn an_invite_whose_answer_is_lost_may_have_been_sent() {
    let pool = Arc::new(Pool {
        fails: Some(HostedPeopleError::Unavailable),
        ..Pool::default()
    });
    let params = json!({ "email": "ben@example.com", "role": "member" });
    assert_eq!(
        ask::<PersonInvite>(&of(&pool), params).await.err(),
        Some(Refused::Unknown(PersonInviteError::PersonStoreUnavailable))
    );
    assert_eq!(pool.asked.lock().unwrap().len(), 1);
}
