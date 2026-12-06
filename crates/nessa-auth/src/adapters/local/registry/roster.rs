use super::*;
use crate::application::hosted_people::{
    HostedAct, HostedPeople, HostedPeopleError, InviteId, InviteRequest, InvitedBy, WaitingInvite,
    INVITE_LIFETIME_SECONDS, MAX_WAITING_INVITES,
};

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

fn drop_lapsed(external: &mut ExternalState, at: u64) {
    external.invites.retain(|invite| at < invite.expires_at);
}

fn store_invite(
    external: &mut ExternalState,
    request: InviteRequest,
    invited_by: ExternalInitiator,
    at: u64,
) -> Result<InviteId, HostedPeopleError> {
    drop_lapsed(external, at);
    external
        .invites
        .retain(|invite| invite.email != request.email.as_str());
    if external.invites.len() >= MAX_WAITING_INVITES {
        return Err(HostedPeopleError::Capacity);
    }
    external.invites_issued = external
        .invites_issued
        .checked_add(1)
        .ok_or(HostedPeopleError::Capacity)?;
    let id = InviteId::numbered(external.invites_issued);
    external.invites.push(Invite {
        id: id.as_str().to_owned(),
        email: request.email.as_str().to_owned(),
        role: InvitedRole::of(request.role),
        display_name: request.display_name.map(|name| name.as_str().to_owned()),
        invited_by,
        at,
        expires_at: at.saturating_add(INVITE_LIFETIME_SECONDS),
    });
    Ok(id)
}

fn hosted_person(
    external: &ExternalState,
    person: &PrincipalId,
) -> Result<(String, String, Standing), HostedPeopleError> {
    external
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
    let (issuer, subject, before) = hosted_person(&registry.external, person)?;
    decide(before)?;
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
            return store_invite(
                &mut registry.external,
                request,
                ExternalInitiator::Principal {
                    id: act.by.as_str().to_owned(),
                },
                act.at,
            )
            .map(Some)
        }
        Command::Withdraw(id) => {
            drop_lapsed(&mut registry.external, act.at);
            let before = registry.external.invites.len();
            registry
                .external
                .invites
                .retain(|invite| invite.id != id.as_str());
            if registry.external.invites.len() == before {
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
        expires_at: invite.expires_at,
    })
}

impl LocalCredentialStore {
    fn roster_write(
        &self,
        act: &HostedAct,
        command: Command<'_>,
    ) -> Result<Option<InviteId>, HostedPeopleError> {
        if act.source != MembershipSource::Roster {
            return Err(HostedPeopleError::NotRoster);
        }
        let mut slot = self.slot().map_err(refusal)?;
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
        if act.source != MembershipSource::Roster {
            return Err(HostedPeopleError::NotRoster);
        }
        let slot = self.registry().map_err(refusal)?;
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
        let mut slot = self.slot().map_err(refusal)?;
        let current = slot.as_ref().ok_or(HostedPeopleError::Unavailable)?;
        let mut next = next_of(current).map_err(refusal)?;
        if !fenced(&mut next, epoch) {
            return Err(HostedPeopleError::Deposed);
        }
        drop_lapsed(&mut next.external, at);
        if !next.external.people.is_empty() || !next.external.invites.is_empty() {
            return Ok(false);
        }
        store_invite(
            &mut next.external,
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

impl HostedPeople for LocalCredentialStore {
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
