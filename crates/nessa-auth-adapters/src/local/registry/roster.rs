use super::*;
use nessa_auth::{
    application::hosted_people::HostedAct, application::hosted_people::HostedPeople,
    application::hosted_people::HostedPeopleError, application::hosted_people::HostedSubject,
    application::hosted_people::InviteId, application::hosted_people::InviteRequest,
    application::hosted_people::InvitedBy, application::hosted_people::ProviderRequest,
    application::hosted_people::ProviderRequests, application::hosted_people::WaitingInvite,
    application::hosted_people::INVITE_LIFETIME_SECONDS,
    application::hosted_people::MAX_WAITING_INVITES,
};

fn keeps_roster(source: MembershipSource) -> bool {
    source == MembershipSource::Roster
}

enum Command<'a> {
    Invite(InviteRequest),
    Withdraw(&'a InviteId),
    Remove(&'a PrincipalId),
    Restore(&'a PrincipalId, ExternalRole),
    SetRole(&'a PrincipalId, ExternalRole),
}

fn refusal(error: LocalStoreError) -> HostedPeopleError {
    match error {
        LocalStoreError::Capacity => HostedPeopleError::Capacity,
        _ => HostedPeopleError::Unavailable,
    }
}

fn drop_lapsed(external: &mut ExternalState, revision: u64, at: u64) {
    external.end_invites(revision, &ExternalInitiator::Deployment, at, |invite| {
        (at >= invite.expires_at).then_some(InviteChange::Lapsed)
    });
}

fn store_invite(
    external: &mut ExternalState,
    revision: u64,
    request: InviteRequest,
    invited_by: ExternalInitiator,
    at: u64,
) -> Result<InviteId, HostedPeopleError> {
    drop_lapsed(external, revision, at);
    let issued = external
        .invites_issued
        .checked_add(1)
        .ok_or(HostedPeopleError::Capacity)?;
    let id = InviteId::numbered(issued);
    external.end_invites(revision, &invited_by, at, |invite| {
        (invite.email == request.email.as_str()).then(|| InviteChange::Replaced {
            by: id.as_str().to_owned(),
        })
    });
    if external.invites.len() >= MAX_WAITING_INVITES {
        return Err(HostedPeopleError::Capacity);
    }
    external.invites_issued = issued;
    external.issue_invite(
        revision,
        Invite {
            id: id.as_str().to_owned(),
            email: request.email.as_str().to_owned(),
            role: InvitedRole::of(request.role),
            display_name: request.display_name.map(|name| name.as_str().to_owned()),
            invited_by,
            at,
            expires_at: at.saturating_add(INVITE_LIFETIME_SECONDS),
        },
    );
    Ok(id)
}

fn hosted_person(
    registry: &Registry,
    person: &PrincipalId,
) -> Result<(String, String, Standing), HostedPeopleError> {
    if let Some(cred) = registry
        .credentials
        .iter()
        .find(|cred| cred.metadata.principal_id == person.as_str())
    {
        if let StoredProof::External(ExternalProof::IdentityToken { issuer, subject }) =
            &cred.verifier
        {
            if let Some(found) = registry.external.person(issuer, subject) {
                return Ok((issuer.clone(), subject.clone(), found.standing));
            }
        }
    }
    registry
        .external
        .people
        .iter()
        .find(|each| ids(&each.issuer, &each.subject).0 == person.as_str())
        .map(|each| (each.issuer.clone(), each.subject.clone(), each.standing))
        .ok_or(HostedPeopleError::NotFound)
}

fn change_standing(
    registry: &mut Registry,
    person: &PrincipalId,
    act: &HostedAct,
    decide: fn(Standing) -> Result<(), HostedPeopleError>,
    after: Standing,
) -> Result<(), HostedPeopleError> {
    let (issuer, subject, before) = hosted_person(registry, person)?;
    decide(before)?;
    if before == Standing::Admin && after != Standing::Admin {
        let another = registry.external.people.iter().any(|each| {
            each.standing == Standing::Admin && (each.issuer != issuer || each.subject != subject)
        });
        if !another {
            return Err(HostedPeopleError::LastAdmin);
        }
    }
    let mut index = Index::of(registry);
    set_standing(
        registry,
        &mut index,
        &issuer,
        &subject,
        after,
        Change {
            cause: ExternalCause::AdminAction,
            initiator: ExternalInitiator::Principal {
                id: act.by.as_str().to_owned(),
            },
            at: act.at,
        },
    );
    if let Some(member) = registry
        .memberships
        .iter_mut()
        .find(|member| member.principal_id == person.as_str())
    {
        match after {
            Standing::Admin => {
                member.role = MembershipRoleDto::Admin;
                member.state = MembershipStateDto::Active;
            }
            Standing::Member => {
                member.role = MembershipRoleDto::Member;
                member.state = MembershipStateDto::Active;
            }
            Standing::Removed => {
                member.state = MembershipStateDto::Disabled;
            }
        }
    }
    Ok(())
}

fn any(_: Standing) -> Result<(), HostedPeopleError> {
    Ok(())
}

fn only_removed(before: Standing) -> Result<(), HostedPeopleError> {
    if before == Standing::Removed {
        Ok(())
    } else {
        Err(HostedPeopleError::Conflict)
    }
}

fn only_active(before: Standing) -> Result<(), HostedPeopleError> {
    if before == Standing::Removed {
        Err(HostedPeopleError::Conflict)
    } else {
        Ok(())
    }
}

fn run(
    registry: &mut Registry,
    act: &HostedAct,
    command: Command<'_>,
) -> Result<Option<InviteId>, HostedPeopleError> {
    match command {
        Command::Invite(request) => {
            let revision = registry.revision;
            return store_invite(
                &mut registry.external,
                revision,
                request,
                ExternalInitiator::Principal {
                    id: act.by.as_str().to_owned(),
                },
                act.at,
            )
            .map(Some);
        }
        Command::Withdraw(id) => {
            let revision = registry.revision;
            drop_lapsed(&mut registry.external, revision, act.at);
            let withdrawn = registry.external.end_invites(
                revision,
                &ExternalInitiator::Principal {
                    id: act.by.as_str().to_owned(),
                },
                act.at,
                |invite| (invite.id == id.as_str()).then_some(InviteChange::Withdrawn),
            );
            if withdrawn == 0 {
                return Err(HostedPeopleError::NotFound);
            }
        }
        Command::Remove(person) => {
            change_standing(registry, person, act, any, Standing::Removed)?;
        }
        Command::Restore(person, role) => {
            change_standing(registry, person, act, only_removed, Standing::role(role))?;
        }
        Command::SetRole(person, role) => {
            change_standing(registry, person, act, only_active, Standing::role(role))?;
        }
    }
    Ok(None)
}

fn waiting(invite: &Invite) -> Option<WaitingInvite> {
    Some(WaitingInvite {
        id: InviteId::parse(&invite.id)?,
        email: NormalizedEmail::parse(&invite.email).ok()?,
        role: invite.role.role(),
        display_name: invite
            .display_name
            .as_ref()
            .and_then(|name| PersonName::new(name.clone()).ok()),
        invited_by: match &invite.invited_by {
            ExternalInitiator::Principal { id } => {
                InvitedBy::Principal(PrincipalId::new(id.clone()).ok()?)
            }
            ExternalInitiator::Deployment | ExternalInitiator::Provider { .. } => {
                InvitedBy::Deployment
            }
        },
        at: invite.at,
        expires_at: Some(invite.expires_at),
    })
}

fn asked(request: &ProviderRequest) -> AskedOfProvider {
    let subject = |subject: &String| subject.clone();
    match request {
        ProviderRequest::Invite { email, role } => AskedOfProvider::Invite {
            email: email.as_str().to_owned(),
            role: InvitedRole::of(*role),
        },
        ProviderRequest::Withdraw { subject: of } => AskedOfProvider::Withdraw {
            subject: subject(of),
        },
        ProviderRequest::Remove { subject: of } => AskedOfProvider::Remove {
            subject: subject(of),
        },
        ProviderRequest::Restore { subject: of, role } => AskedOfProvider::Restore {
            subject: subject(of),
            role: InvitedRole::of(*role),
        },
        ProviderRequest::SetRole { subject: of, role } => AskedOfProvider::SetRole {
            subject: subject(of),
            role: InvitedRole::of(*role),
        },
    }
}

fn keep_request(registry: &mut Registry, issuer: &str, request: &ProviderRequest, act: &HostedAct) {
    let sequence = registry
        .external
        .provider_requests
        .last()
        .map_or(1, |last| last.sequence + 1);
    registry
        .external
        .provider_requests
        .push(ProviderRequestRecord {
            sequence,
            revision: registry.revision,
            issuer: issuer.to_owned(),
            asked: asked(request),
            initiator: ExternalInitiator::Principal {
                id: act.by.as_str().to_owned(),
            },
            at: act.at,
        });
    let overflow = registry
        .external
        .provider_requests
        .len()
        .saturating_sub(KEPT_PROVIDER_REQUESTS);
    registry.external.provider_requests.drain(..overflow);
}

impl PeopleStore {
    fn roster_write(
        &self,
        act: &HostedAct,
        command: Command<'_>,
    ) -> Result<Option<InviteId>, HostedPeopleError> {
        if !keeps_roster(act.source) {
            return Err(HostedPeopleError::ManagedByProvider);
        }
        let mut slot = self.file.slot().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        let mut next = next_of(current).map_err(refusal)?;
        if !fenced(&mut next, act.epoch) {
            return Err(HostedPeopleError::Deposed);
        }
        let issued = run(&mut next, act, command)?;
        self.commit_external(&mut slot, next).map_err(refusal)?;
        Ok(issued)
    }

    fn waiting_invites(&self, act: &HostedAct) -> Result<Vec<WaitingInvite>, HostedPeopleError> {
        if !keeps_roster(act.source) {
            return Err(HostedPeopleError::ManagedByProvider);
        }
        let slot = self.file.registry().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        Ok(current
            .external
            .invites
            .iter()
            .filter(|invite| act.at < invite.expires_at)
            .filter_map(waiting)
            .collect())
    }

    fn seed_admin_invite(
        &self,
        email: &NormalizedEmail,
        at: u64,
        epoch: u64,
    ) -> Result<bool, HostedPeopleError> {
        let mut slot = self.file.slot().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        let mut next = next_of(current).map_err(refusal)?;
        if !fenced(&mut next, epoch) {
            return Err(HostedPeopleError::Deposed);
        }
        let revision = next.revision;
        drop_lapsed(&mut next.external, revision, at);
        if !next.external.people.is_empty() || !next.external.invites.is_empty() {
            return Ok(false);
        }
        store_invite(
            &mut next.external,
            revision,
            InviteRequest {
                email: email.clone(),
                role: ExternalRole::Admin,
                display_name: None,
            },
            ExternalInitiator::Deployment,
            at,
        )?;
        self.commit_external(&mut slot, next).map_err(refusal)?;
        Ok(true)
    }
}

impl PeopleStore {
    fn hosted_subject(&self, person: &PrincipalId) -> Result<HostedSubject, HostedPeopleError> {
        let slot = self.file.registry().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        let (issuer, subject, _) = hosted_person(current, person)?;
        Ok(HostedSubject { issuer, subject })
    }

    fn record_provider_request(
        &self,
        issuer: &str,
        request: &ProviderRequest,
        act: &HostedAct,
    ) -> Result<(), HostedPeopleError> {
        if act.source != MembershipSource::Listing {
            return Err(HostedPeopleError::ManagedByProvider);
        }
        let mut slot = self.file.slot().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        let mut next = next_of(current).map_err(refusal)?;
        if !fenced(&mut next, act.epoch) {
            return Err(HostedPeopleError::Deposed);
        }
        keep_request(&mut next, issuer, request, act);
        self.commit_external(&mut slot, next).map_err(refusal)
    }
}

impl ProviderRequests for PeopleStore {
    fn subject_of<'a>(
        &'a self,
        person: &'a PrincipalId,
    ) -> PortFuture<'a, HostedSubject, HostedPeopleError> {
        Box::pin(async move { self.hosted_subject(person) })
    }

    fn record<'a>(
        &'a self,
        issuer: &'a str,
        request: &'a ProviderRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.record_provider_request(issuer, request, act) })
    }
}

impl HostedPeople for PeopleStore {
    fn manages(&self, source: MembershipSource) -> bool {
        keeps_roster(source)
    }

    fn invite<'a>(
        &'a self,
        request: InviteRequest,
        act: &'a HostedAct,
    ) -> PortFuture<'a, InviteId, HostedPeopleError> {
        Box::pin(async move {
            self.roster_write(act, Command::Invite(request))?
                .ok_or(HostedPeopleError::Unavailable)
        })
    }

    fn withdraw<'a>(
        &'a self,
        invite: &'a InviteId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.roster_write(act, Command::Withdraw(invite)).map(drop) })
    }

    fn remove<'a>(
        &'a self,
        person: &'a PrincipalId,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.roster_write(act, Command::Remove(person)).map(drop) })
    }

    fn restore<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            self.roster_write(act, Command::Restore(person, role))
                .map(drop)
        })
    }

    fn set_role<'a>(
        &'a self,
        person: &'a PrincipalId,
        role: ExternalRole,
        act: &'a HostedAct,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move {
            self.roster_write(act, Command::SetRole(person, role))
                .map(drop)
        })
    }

    fn list_invites<'a>(
        &'a self,
        act: &'a HostedAct,
    ) -> PortFuture<'a, Vec<WaitingInvite>, HostedPeopleError> {
        Box::pin(async move { self.waiting_invites(act) })
    }

    fn seed_first_admin<'a>(
        &'a self,
        email: &'a NormalizedEmail,
        at: u64,
        epoch: u64,
    ) -> PortFuture<'a, bool, HostedPeopleError> {
        Box::pin(async move { self.seed_admin_invite(email, at, epoch) })
    }
}

#[cfg(test)]
#[path = "roster_tests.rs"]
mod tests;
