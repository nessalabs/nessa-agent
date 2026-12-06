use super::*;
use crate::adapters::listing::test_support::{listed, MemoryList, LIST_ISSUER};
use crate::application::hosted_people::HostedSubject;
use crate::domain::PersonName;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

const NOW: u64 = 70_000;

#[derive(Default)]
struct Counted(AtomicUsize);

impl ListingNudge for Counted {
    fn nudge(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct Kept {
    people: Mutex<HashMap<String, HostedSubject>>,
    asked: Mutex<Vec<(String, ProviderRequest, HostedAct)>>,
    deposed: AtomicBool,
}

impl ProviderRequests for Kept {
    fn subject_of<'a>(
        &'a self,
        person: &'a PrincipalId,
    ) -> PortFuture<'a, HostedSubject, HostedPeopleError> {
        Box::pin(async move {
            self.people
                .lock()
                .unwrap()
                .get(person.as_str())
                .cloned()
                .ok_or(HostedPeopleError::NotFound)
        })
    }

    fn record<'a>(
        &'a self,
        issuer: &'a str,
        request: &'a ProviderRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            if self.deposed.load(Ordering::SeqCst) {
                return Err(HostedPeopleError::Deposed);
            }
            self.asked
                .lock()
                .unwrap()
                .push((issuer.to_owned(), request.clone(), act.clone()));
            Ok(())
        })
    }
}

struct Managed {
    list: Arc<MemoryList>,
    nudges: Arc<Counted>,
    kept: Arc<Kept>,
    people: ManagedPeople,
}

fn managed() -> Managed {
    let list = Arc::new(MemoryList::default());
    let nudges = Arc::new(Counted::default());
    let kept = Arc::new(Kept::default());
    Managed {
        people: ManagedPeople {
            provider: list.clone(),
            requests: kept.clone(),
            nudge: nudges.clone(),
        },
        list,
        nudges,
        kept,
    }
}

impl Managed {
    fn person(&self, principal: &str, issuer: &str, subject: &str) -> PrincipalId {
        self.list.set(listed(subject, ExternalRole::Member, None));
        self.kept.people.lock().unwrap().insert(
            principal.to_owned(),
            HostedSubject {
                issuer: issuer.to_owned(),
                subject: subject.to_owned(),
            },
        );
        PrincipalId::new(principal).unwrap()
    }

    fn nudged(&self) -> usize {
        self.nudges.0.load(Ordering::SeqCst)
    }

    fn asked(&self) -> Vec<(String, ProviderRequest, HostedAct)> {
        self.kept.asked.lock().unwrap().clone()
    }

    async fn listed_subjects(&self) -> Vec<String> {
        use crate::adapters::listing::MemberList;
        self.list
            .list("acme-pool", NOW)
            .await
            .unwrap()
            .into_iter()
            .map(|member| member.subject)
            .collect()
    }
}

fn act(source: MembershipSource) -> HostedAct {
    HostedAct {
        by: PrincipalId::new("acting-admin").unwrap(),
        epoch: 1,
        at: NOW,
        source,
    }
}

fn asks(address: &str) -> InviteRequest {
    InviteRequest {
        email: NormalizedEmail::parse(address).unwrap(),
        role: ExternalRole::Member,
        display_name: Some(PersonName::new("Ned New").unwrap()),
    }
}

#[tokio::test]
async fn spec_idp_006_only_a_listing_source_reaches_the_provider() {
    let managed = managed();
    let person = managed.person("p-1", LIST_ISSUER, "sub-1");
    for source in [
        MembershipSource::Feed,
        MembershipSource::Roster,
        MembershipSource::Token,
    ] {
        let other = act(source);
        let refused = Err(HostedPeopleError::ManagedByProvider);
        assert!(!managed.people.manages(source));
        assert_eq!(
            managed.people.invite(asks("ned@example.com"), &other).await,
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(
            managed.people.list_invites(&other).await,
            Err(HostedPeopleError::ManagedByProvider)
        );
        assert_eq!(managed.people.remove(&person, &other).await, refused);
        assert_eq!(
            managed
                .people
                .restore(&person, ExternalRole::Admin, &other)
                .await,
            refused
        );
        assert_eq!(
            managed
                .people
                .set_role(&person, ExternalRole::Admin, &other)
                .await,
            refused
        );
        assert_eq!(
            managed
                .people
                .withdraw(&InviteId::of_subject("sub-1").unwrap(), &other)
                .await,
            refused
        );
    }
    assert!(managed.people.manages(MembershipSource::Listing));
    assert!(managed.list.invited().await.unwrap().is_empty());
    assert_eq!(managed.listed_subjects().await, ["sub-1"]);
    assert_eq!(managed.nudged(), 0);
    assert!(managed.asked().is_empty());
}

#[tokio::test]
async fn spec_idp_007_what_an_admin_asked_is_kept_before_the_provider_is_called() {
    let managed = managed();
    let person = managed.person("p-1", LIST_ISSUER, "sub-1");
    managed.list.refusing.store(true, Ordering::SeqCst);
    let listing = act(MembershipSource::Listing);
    assert_eq!(
        managed.people.remove(&person, &listing).await,
        Err(HostedPeopleError::Unavailable)
    );
    assert_eq!(
        managed.asked(),
        [(
            LIST_ISSUER.to_owned(),
            ProviderRequest::Remove {
                subject: "sub-1".into()
            },
            listing.clone()
        )]
    );
    assert_eq!(
        managed.nudged(),
        1,
        "a call that may have half landed still wakes the loop"
    );

    managed.list.refusing.store(false, Ordering::SeqCst);
    managed.list.set(listed("sub-9", ExternalRole::Admin, None));
    managed
        .people
        .invite(asks("ned@example.com"), &listing)
        .await
        .unwrap();
    managed
        .people
        .set_role(&person, ExternalRole::Admin, &listing)
        .await
        .unwrap();
    managed.people.remove(&person, &listing).await.unwrap();
    managed
        .people
        .restore(&person, ExternalRole::Member, &listing)
        .await
        .unwrap();
    managed
        .people
        .withdraw(&InviteId::of_subject("invited-1").unwrap(), &listing)
        .await
        .unwrap();
    let asked: Vec<ProviderRequest> = managed
        .asked()
        .into_iter()
        .skip(1)
        .map(|(_, request, _)| request)
        .collect();
    assert_eq!(
        asked,
        [
            ProviderRequest::Invite {
                email: NormalizedEmail::parse("ned@example.com").unwrap(),
                role: ExternalRole::Member
            },
            ProviderRequest::SetRole {
                subject: "sub-1".into(),
                role: ExternalRole::Admin
            },
            ProviderRequest::Remove {
                subject: "sub-1".into()
            },
            ProviderRequest::Restore {
                subject: "sub-1".into(),
                role: ExternalRole::Member
            },
            ProviderRequest::Withdraw {
                subject: "invited-1".into()
            },
        ]
    );
    assert_eq!(managed.nudged(), 6, "every provider call wakes the loop");
}

#[tokio::test]
async fn spec_idp_010_the_provider_refuses_to_lose_its_only_admin() {
    let managed = managed();
    let person = managed.person("p-1", LIST_ISSUER, "sub-1");
    let listing = act(MembershipSource::Listing);
    managed
        .people
        .set_role(&person, ExternalRole::Admin, &listing)
        .await
        .unwrap();
    assert_eq!(
        managed.people.remove(&person, &listing).await,
        Err(HostedPeopleError::LastAdmin)
    );
    assert_eq!(
        managed
            .people
            .set_role(&person, ExternalRole::Member, &listing)
            .await,
        Err(HostedPeopleError::LastAdmin)
    );
    managed.list.set(listed("sub-9", ExternalRole::Admin, None));
    managed
        .people
        .set_role(&person, ExternalRole::Member, &listing)
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_idp_007_a_request_that_cannot_be_kept_asks_the_provider_nothing() {
    let managed = managed();
    let person = managed.person("p-1", LIST_ISSUER, "sub-1");
    managed.kept.deposed.store(true, Ordering::SeqCst);
    let listing = act(MembershipSource::Listing);
    assert_eq!(
        managed.people.remove(&person, &listing).await,
        Err(HostedPeopleError::Deposed)
    );
    assert_eq!(
        managed
            .people
            .invite(asks("ned@example.com"), &listing)
            .await,
        Err(HostedPeopleError::Deposed)
    );
    assert_eq!(managed.listed_subjects().await, ["sub-1"]);
    assert!(managed.list.invited().await.unwrap().is_empty());
    assert_eq!(managed.nudged(), 0);
}

#[tokio::test]
async fn spec_idp_006_a_person_of_another_issuer_or_nobody_is_not_found() {
    let managed = managed();
    let elsewhere = managed.person("p-2", "https://another.example", "sub-1");
    let listing = act(MembershipSource::Listing);
    for person in [elsewhere, PrincipalId::new("nobody").unwrap()] {
        assert_eq!(
            managed.people.remove(&person, &listing).await,
            Err(HostedPeopleError::NotFound)
        );
    }
    assert_eq!(managed.listed_subjects().await, ["sub-1"]);
    assert!(managed.asked().is_empty());
    assert_eq!(managed.nudged(), 0);
}

#[tokio::test]
async fn spec_idp_006_a_provider_invite_is_named_by_its_subject() {
    let managed = managed();
    let listing = act(MembershipSource::Listing);
    let invite = managed
        .people
        .invite(asks("ned@example.com"), &listing)
        .await
        .unwrap();
    assert_eq!(invite.subject(), Some("invited-1"));
    assert_eq!(InviteId::parse(invite.as_str()), Some(invite.clone()));
    let waiting = managed.people.list_invites(&listing).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].id, invite);
    assert_eq!(waiting[0].invited_by, InvitedBy::Provider);
    assert_eq!(waiting[0].expires_at, None);
    assert_eq!(
        managed
            .people
            .withdraw(&InviteId::numbered(1), &listing)
            .await,
        Err(HostedPeopleError::NotFound)
    );
    assert_eq!(managed.list.invited().await.unwrap().len(), 1);
}

#[test]
fn spec_idp_006_invite_ids_order_numbered_first_and_refuse_odd_subjects() {
    let mut ids = [
        InviteId::of_subject("b").unwrap(),
        InviteId::numbered(10),
        InviteId::of_subject("a").unwrap(),
        InviteId::numbered(2),
    ];
    ids.sort();
    let texts: Vec<&str> = ids.iter().map(InviteId::as_str).collect();
    assert_eq!(texts, ["inv_2", "inv_10", "sub_a", "sub_b"]);
    for odd in ["", "a b", "a\"b", "a/b", &"x".repeat(129)] {
        assert_eq!(InviteId::of_subject(odd), None, "{odd:?}");
        assert_eq!(InviteId::parse(&format!("sub_{odd}")), None);
    }
    assert_eq!(InviteId::parse("inv_01"), None);
    assert_eq!(InviteId::numbered(3).subject(), None);
}
