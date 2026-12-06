use super::hosted_people::{
    HostedAct, HostedPeople, HostedPeopleError, InviteId, InviteRequest, InvitedBy,
    MemberManagement, ProviderRequest, ProviderRequests, WaitingInvite,
};
use super::identity_verifier::{ExternalRole, ListingNudge, MembershipSource};
use super::ports::PortFuture;
use crate::domain::{NormalizedEmail, PrincipalId};
use std::sync::Arc;

pub struct ManagedPeople {
    pub provider: Arc<dyn MemberManagement>,
    pub requests: Arc<dyn ProviderRequests>,
    pub nudge: Arc<dyn ListingNudge>,
}

fn manages(source: MembershipSource) -> bool {
    source == MembershipSource::Listing
}

fn listing(act: &HostedAct) -> Result<(), HostedPeopleError> {
    if manages(act.source) {
        Ok(())
    } else {
        Err(HostedPeopleError::ManagedByProvider)
    }
}

impl ManagedPeople {
    async fn subject(&self, person: &PrincipalId) -> Result<String, HostedPeopleError> {
        let hosted = self.requests.subject_of(person).await?;
        if hosted.issuer == self.provider.issuer() {
            Ok(hosted.subject)
        } else {
            Err(HostedPeopleError::NotFound)
        }
    }

    async fn asked(
        &self,
        request: &ProviderRequest,
        act: &HostedAct,
    ) -> Result<(), HostedPeopleError> {
        self.requests
            .record(self.provider.issuer(), request, act)
            .await
    }

    fn answered<T>(&self, answer: Result<T, HostedPeopleError>) -> Result<T, HostedPeopleError> {
        self.nudge.nudge();
        answer
    }
}

impl HostedPeople for ManagedPeople {
    fn manages(&self, source: MembershipSource) -> bool {
        manages(source)
    }

    fn invite<'a>(
        &'a self,
        request: InviteRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, InviteId, HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let asked = ProviderRequest::Invite {
                email: request.email.clone(),
                role: request.role,
            };
            self.asked(&asked, act).await?;
            let subject = self.answered(self.provider.invite(&request).await)?;
            InviteId::of_subject(&subject).ok_or(HostedPeopleError::Unavailable)
        })
    }

    fn withdraw<'a>(
        &'a self,
        invite: &'a InviteId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let subject = invite.subject().ok_or(HostedPeopleError::NotFound)?;
            let asked = ProviderRequest::Withdraw {
                subject: subject.to_owned(),
            };
            self.asked(&asked, act).await?;
            self.answered(self.provider.withdraw(subject).await)
        })
    }

    fn remove<'a>(
        &'a self,
        person: &'a PrincipalId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let subject = self.subject(person).await?;
            let asked = ProviderRequest::Remove {
                subject: subject.clone(),
            };
            self.asked(&asked, act).await?;
            self.answered(self.provider.remove(&subject).await)
        })
    }

    fn restore<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let subject = self.subject(person).await?;
            let asked = ProviderRequest::Restore {
                subject: subject.clone(),
                role,
            };
            self.asked(&asked, act).await?;
            self.answered(self.provider.restore(&subject, role).await)
        })
    }

    fn set_role<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let subject = self.subject(person).await?;
            let asked = ProviderRequest::SetRole {
                subject: subject.clone(),
                role,
            };
            self.asked(&asked, act).await?;
            self.answered(self.provider.set_role(&subject, role).await)
        })
    }

    fn list_invites<'a>(
        &'a self,
        act: &'a HostedAct,
    ) -> PortFuture<'a, Vec<WaitingInvite>, HostedPeopleError> {
        Box::pin(async move {
            listing(act)?;
            let invited = self.provider.invited().await?;
            Ok(invited
                .into_iter()
                .filter_map(|invite| {
                    Some(WaitingInvite {
                        id: InviteId::of_subject(&invite.subject)?,
                        email: invite.email,
                        role: invite.role,
                        display_name: invite.display_name,
                        invited_by: InvitedBy::Provider,
                        at: invite.at,
                        expires_at: None,
                    })
                })
                .collect())
        })
    }

    fn seed_first_admin<'a>(
        &'a self,
        _email: &'a NormalizedEmail,
        _at: u64,
        _epoch: u64,
    ) -> PortFuture<'a, bool, HostedPeopleError> {
        Box::pin(async { Ok(false) })
    }
}

#[cfg(test)]
#[path = "../../tests/application/managed_people.rs"]
mod tests;
