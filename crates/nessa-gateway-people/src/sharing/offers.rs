use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use nessa_auth::application::ports::Clock;
use nessa_auth::domain::org_statement::{org_of_qualified, org_qualified, split_org_qualified};
use nessa_auth::domain::{GroupId, OrganizationId, OwnerRef, PrincipalId};
use nessa_enterprise::application::{ApplyAnswer, VisitorDecision, VisitorPolicyEvaluator};
use nessa_enterprise::domain::{
    fresh, sibling_facts, EnterpriseView, PersonId, ShareSubject, Sharing, VisitorShareGrantFacts,
};
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_enterprise::link::visitor::{sharing_out_now, OfferLedger};
use tokio::sync::{Mutex, MutexGuard, Notify};

use super::WorkShares;

const TRY_AGAIN: Duration = Duration::from_secs(5);

pub struct EnterpriseOffers {
    linked: Arc<LinkedOrganization>,
    ledger: Arc<OfferLedger>,
    policy: Arc<dyn VisitorPolicyEvaluator>,
    turn: Mutex<()>,
    try_again: Notify,
}

enum Told {
    Confirmed,
    TryAgain,
    Refused,
}

impl EnterpriseOffers {
    pub fn new(
        linked: Arc<LinkedOrganization>,
        ledger: Arc<OfferLedger>,
        policy: Arc<dyn VisitorPolicyEvaluator>,
    ) -> Self {
        Self {
            linked,
            ledger,
            policy,
            turn: Mutex::new(()),
            try_again: Notify::new(),
        }
    }

    pub(super) async fn one_at_a_time(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().await
    }

    pub(super) async fn may_reach(
        &self,
        subject: &OwnerRef,
        theirs: &str,
        now_ms: u64,
    ) -> Option<ShareSubject> {
        let theirs = OrganizationId::new(theirs).ok()?;
        let offered = offered_subject(subject)?;
        let sharing_out = sharing_out_now(&self.linked).await;
        let view = self.linked.link.cache().held();
        let facts = view.map_or(
            VisitorShareGrantFacts {
                view_fresh: false,
                sharing_out,
                sibling_joined: false,
                sibling_sharing_in: false,
                subject_present: false,
            },
            |view| VisitorShareGrantFacts {
                view_fresh: fresh(&view, now_ms),
                sharing_out,
                sibling_joined: theirs != *view.organization() && view.is_joined(&theirs),
                sibling_sharing_in: view
                    .org(&theirs)
                    .is_some_and(|entry| entry.effective_policy.sharing_in == Sharing::On),
                subject_present: is_present(&view, &theirs, &offered, now_ms),
            },
        );
        match self.policy.evaluate_share_grant(&facts) {
            VisitorDecision::Allow => Some(offered),
            VisitorDecision::Deny(_) => None,
        }
    }

    pub(super) async fn granted(
        &self,
        _: &MutexGuard<'_, ()>,
        shares: &dyn WorkShares,
        organization: &OrganizationId,
        subject: &OwnerRef,
        offered: &ShareSubject,
        now_ms: u64,
    ) {
        let subjects = std::slice::from_ref(subject);
        if shares.any_live(organization, subjects, now_ms).await != Ok(true) {
            return;
        }
        let entry = self.ledger.offer(offered.clone());
        if matches!(self.publish(offered, entry.revision).await, Told::TryAgain) {
            self.try_again.notify_one();
        }
    }

    pub(super) async fn revoked(
        &self,
        _: &MutexGuard<'_, ()>,
        shares: &dyn WorkShares,
        organization: &OrganizationId,
        subject: &OwnerRef,
        offered: &ShareSubject,
        now_ms: u64,
    ) {
        let subjects = self.same_person(subject, offered);
        if shares.any_live(organization, &subjects, now_ms).await != Ok(false) {
            return;
        }
        if self.ledger.get(offered).is_none_or(|entry| !entry.live) {
            return;
        }
        let Some(entry) = self.ledger.withdraw(offered) else {
            return;
        };
        if matches!(self.withdraw(offered, entry.revision).await, Told::TryAgain) {
            self.try_again.notify_one();
        }
    }

    pub async fn restore_and_follow(
        self: Arc<Self>,
        shares: Arc<dyn WorkShares>,
        organization: OrganizationId,
        clock: Arc<dyn Clock>,
    ) -> impl Future<Output = ()> + Send + 'static {
        let mut views = self.linked.link.cache().subscribe_views();
        let now = clock.unix_milliseconds();
        let mut pending = self.restore(shares.as_ref(), &organization, now).await;
        async move {
            loop {
                let again = async {
                    if pending {
                        nessa_timer::clock::sleep(TRY_AGAIN).await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                };
                tokio::select! {
                    changed = views.changed() => {
                        if changed.is_err() {
                            break;
                        }
                    }
                    () = self.try_again.notified() => {}
                    () = again => {}
                }
                let now = clock.unix_milliseconds();
                pending = self.restore(shares.as_ref(), &organization, now).await;
            }
        }
    }

    pub async fn restore(
        &self,
        shares: &dyn WorkShares,
        organization: &OrganizationId,
        now_ms: u64,
    ) -> bool {
        let _turn = self.one_at_a_time().await;
        let Some(view) = self.linked.link.cache().held() else {
            return false;
        };
        let linked = shares.linked_organization().await.ok().flatten();
        let subjects = match shares.subjects_elsewhere(organization, now_ms).await {
            Ok(subjects) => subjects,
            Err(error) => {
                tracing::warn!(
                    ?error,
                    "could not read live cross-org shares; enterprise offers not restored"
                );
                return true;
            }
        };
        let mut live = BTreeMap::new();
        let mut withdrawn = BTreeMap::new();
        for row in subjects {
            let theirs = org_of_qualified(row.subject.id());
            if linked.is_some() && linked.as_ref().map(OrganizationId::as_str) == theirs {
                continue;
            }
            let Some(offered) = offered_subject(&row.subject) else {
                continue;
            };
            let known = if row.live { &mut live } else { &mut withdrawn };
            let highest = known.entry(offered).or_insert(row.max_sequence);
            *highest = row.max_sequence.max(*highest);
        }
        let ours = view.offers().iter();
        let ours = ours.filter(|offer| &offer.resource_org == organization);
        let ours = ours.map(|offer| (offer.subject.clone(), offer.offer_revision));
        let joined = view.is_joined(organization);
        let plan = self
            .ledger
            .restore_from_view_and_shares(joined, ours, &live, &withdrawn);
        let mut pending = false;
        for (offered, revision) in plan.to_publish {
            pending |= matches!(self.publish(&offered, revision).await, Told::TryAgain);
        }
        for (offered, revision) in plan.to_withdraw {
            pending |= matches!(self.withdraw(&offered, revision).await, Told::TryAgain);
        }
        pending
    }

    async fn publish(&self, offered: &ShareSubject, revision: u64) -> Told {
        let answer = self.linked.link.offer(offered.clone(), revision).await;
        let told = told(answer);
        match told {
            Told::Confirmed => self.ledger.confirm_publish(offered, revision),
            Told::TryAgain | Told::Refused => tracing::warn!(
                ?offered,
                revision,
                ?answer,
                "enterprise offer publish did not commit"
            ),
        }
        told
    }

    async fn withdraw(&self, offered: &ShareSubject, revision: u64) -> Told {
        let link = &self.linked.link;
        let answer = link.withdraw_offer(offered.clone(), revision).await;
        let told = told(answer);
        match told {
            Told::Confirmed => self.ledger.confirm_withdraw(offered, revision),
            Told::TryAgain | Told::Refused => tracing::warn!(
                ?offered,
                revision,
                ?answer,
                "enterprise offer withdrawal did not commit"
            ),
        }
        told
    }

    fn same_person(&self, subject: &OwnerRef, offered: &ShareSubject) -> Vec<OwnerRef> {
        let mut subjects = vec![subject.clone()];
        let view = self.linked.link.cache().held();
        if let (ShareSubject::Person(person), Some(view)) = (offered, view) {
            for entry in view.orgs() {
                let theirs = &entry.organization;
                if theirs == view.organization() || !view.is_joined(theirs) {
                    continue;
                }
                let known = org_qualified(theirs, person.as_str());
                let known = known.and_then(|known| PrincipalId::new(known).ok());
                let Some(known) = known.map(OwnerRef::Person) else {
                    continue;
                };
                if !subjects.contains(&known) {
                    subjects.push(known);
                }
            }
        }
        subjects
    }
}

fn told(answer: ApplyAnswer) -> Told {
    match answer {
        ApplyAnswer::Committed | ApplyAnswer::Unchanged => Told::Confirmed,
        ApplyAnswer::Busy | ApplyAnswer::Unreachable => Told::TryAgain,
        ApplyAnswer::Refused(_) => Told::Refused,
    }
}

fn is_present(
    view: &EnterpriseView,
    theirs: &OrganizationId,
    offered: &ShareSubject,
    now_ms: u64,
) -> bool {
    match offered {
        ShareSubject::Person(person) => {
            sibling_facts(view, theirs, person, now_ms).active_member_of_signer
        }
        ShareSubject::Team {
            organization,
            group,
        } => {
            let mut teams = view.teams().iter();
            organization == theirs
                && teams.any(|team| team.organization == *theirs && team.group == *group)
        }
    }
}

pub(super) fn offered_subject(subject: &OwnerRef) -> Option<ShareSubject> {
    let (organization, id) = split_org_qualified(subject.id())?;
    Some(match subject {
        OwnerRef::Person(_) => ShareSubject::Person(PersonId::new(id).ok()?),
        OwnerRef::Group(_) => ShareSubject::Team {
            organization: OrganizationId::new(organization).ok()?,
            group: GroupId::new(id).ok()?,
        },
    })
}
