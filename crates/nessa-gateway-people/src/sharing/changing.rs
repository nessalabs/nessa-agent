use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use nessa_auth::domain::org_statement::org_of_qualified;
use nessa_auth::domain::{GroupStatus, OrganizationId, OwnerRef};
use nessa_contract_people::methods::{SharesRevoke, SharesSet};
use nessa_contract_people::methods::{SharesRevokeError, SharesSetError};
use nessa_contract_people::shapes::{
    ShareChangeResult, SharedResourceRef, SharesRevokeParams, SharesSetParams,
};
use nessa_conversation::application::{ResourceShareTransition, ShareAnswer, ShareAsk};
use nessa_gateway_frame::{Caller, Handle, Refused};

use super::offers::offered_subject;
use super::refusals::FromShares;
use super::wire::{resource, role, subject};
use super::{NotShared, SharingArea, WorkShares};

#[async_trait]
impl Handle<SharesSet> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SharesSetParams,
    ) -> Result<ShareChangeResult, Refused<SharesSetError>> {
        let grant = ResourceShareTransition::Grant {
            role: role(params.access),
            ends_at_ms: params.ends_at_ms,
        };
        let ask = ask(
            params.resource,
            subject(&params.subject)?,
            grant,
            params.if_revision,
        )?;
        let changed = self.change(caller, params.request_id, ask).await?;
        changed.ok_or(Refused::Because(SharesSetError::ShareSubjectNotFound))
    }
}

#[async_trait]
impl Handle<SharesRevoke> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SharesRevokeParams,
    ) -> Result<ShareChangeResult, Refused<SharesRevokeError>> {
        let ask = ask(
            params.resource,
            subject(&params.subject)?,
            ResourceShareTransition::Revoke,
            params.if_revision,
        )?;
        let changed = self.change(caller, params.request_id, ask).await?;
        changed.ok_or(Refused::Because(SharesRevokeError::ShareNotFound))
    }
}

fn ask<E>(
    reference: SharedResourceRef,
    subject: OwnerRef,
    transition: ResourceShareTransition,
    expected_revision: Option<u64>,
) -> Result<ShareAsk, Refused<E>> {
    let (kind, id) = resource(reference)?;
    Ok(ShareAsk {
        kind,
        id,
        subject,
        transition,
        expected_revision,
        enterprise_subject: false,
    })
}

impl SharingArea {
    async fn change<E: FromShares>(
        &self,
        caller: &Caller,
        request_id: String,
        mut ask: ShareAsk,
    ) -> Result<Option<ShareChangeResult>, Refused<E>> {
        let _still_current = match &self.admission {
            Some(admission) => {
                let held = admission.hold(caller.credential()).await;
                Some(held.map_err(|_| Refused::nothing_done(E::UNAVAILABLE))?)
            }
            None => None,
        };
        let shares = self.shares()?;
        let organization = caller.organization();
        let who = ask.subject.clone();
        let granting = matches!(ask.transition, ResourceShareTransition::Grant { .. });
        let offers = self.offers.as_deref();

        let mut elsewhere = org_of_qualified(who.id());
        if let Some(theirs) = elsewhere {
            if is_linked(shares, theirs).await.map_err(unread)? {
                elsewhere = None;
            }
        }
        let may_reach = match elsewhere.zip(offers) {
            Some((theirs, offers)) => offers.may_reach(&who, theirs, self.now()).await,
            None => None,
        };
        ask.enterprise_subject = may_reach.is_some();
        let offered = match may_reach.clone() {
            None if !granting && elsewhere.is_some() => offered_subject(&who),
            reached => reached,
        };
        let offer = offered.zip(offers);
        let one_at_a_time = match &offer {
            Some((_, offers)) => Some(offers.one_at_a_time().await),
            None => None,
        };

        let reached = may_reach.is_some();
        let judged = AtomicBool::new(true);
        let eligible = Box::pin(async {
            let eligible = self.is_eligible(shares, organization, &who, reached);
            let eligible = eligible.await;
            judged.store(eligible.is_ok(), Ordering::Relaxed);
            eligible
        });
        let request = request_id.clone();
        let changed = shares.change(caller, request, ask, self.now(), eligible);
        let changed = changed.await;
        if changed.is_err() && !judged.load(Ordering::Relaxed) {
            return Err(Refused::nothing_done(E::UNAVAILABLE));
        }
        let changed = changed.map_err(E::asked);
        if matches!(
            changed,
            Err(Refused::Unknown(_) | Refused::UnknownShared(_))
        ) {
            self.reaches_may_have_changed();
        }
        let receipt = match changed? {
            ShareAnswer::Done(receipt) => receipt,
            ShareAnswer::SubjectNotFound => return Ok(None),
        };
        if let Some(((offered, offers), turn)) = offer.zip(one_at_a_time) {
            let now = self.now();
            if granting {
                offers
                    .granted(&turn, shares, organization, &who, &offered, now)
                    .await;
            } else {
                offers
                    .revoked(&turn, shares, organization, &who, &offered, now)
                    .await;
            }
        }
        if receipt.applied {
            self.reaches_may_have_changed();
        }
        Ok(Some(ShareChangeResult {
            request_id,
            applied: receipt.applied,
            revision: receipt.revision,
        }))
    }

    fn reaches_may_have_changed(&self) {
        if let Some(reaches) = &self.reaches {
            reaches.may_have_changed();
        }
    }

    async fn is_eligible(
        &self,
        shares: &dyn WorkShares,
        organization: &OrganizationId,
        subject: &OwnerRef,
        reached: bool,
    ) -> Result<bool, NotShared> {
        if let Some(theirs) = org_of_qualified(subject.id()) {
            return Ok(reached || is_linked(shares, theirs).await?);
        }
        match subject {
            OwnerRef::Person(person) => shares.is_active(organization, person),
            OwnerRef::Group(group) => {
                let view = self.groups.groups(organization).await;
                let view = view.map_err(|_| NotShared::Unavailable)?;
                Ok(view
                    .groups
                    .iter()
                    .any(|live| &live.id == group && live.status == GroupStatus::Active))
            }
        }
    }

    pub(super) fn now(&self) -> u64 {
        self.clock.unix_milliseconds()
    }
}

async fn is_linked(shares: &dyn WorkShares, organization: &str) -> Result<bool, NotShared> {
    let linked = shares.linked_organization().await?;
    Ok(linked.is_some_and(|linked| linked.as_str() == organization))
}

fn unread<E: FromShares>(_: NotShared) -> Refused<E> {
    Refused::nothing_done(E::UNAVAILABLE)
}
