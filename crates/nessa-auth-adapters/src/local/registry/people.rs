use super::{LocalStoreError, Registry, RegistryFile, RegistrySlot};
use std::sync::Arc;

pub struct PeopleStore {
    pub(in crate::local::registry) file: Arc<RegistryFile>,
}

impl PeopleStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self { file }
    }
}
use nessa_auth::{
    application::credential_registry::CredentialRegistryFault,
    application::credential_registry::RegistryInvariant, application::dto::InitiatorDto,
    application::dto::MembershipStateDto, application::dto::PrincipalInputDto,
    application::dto::PrincipalKindDto, application::people_admin::PersonAdmin,
    application::people_admin::PersonAdminError, application::people_admin::PersonRenameRequest,
    application::ports::PortFuture, domain::OrganizationId, domain::PersonName,
    domain::PrincipalId,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const KEPT_PERSON_RENAMES: usize = 512;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StoredPersonRename {
    sequence: u64,
    revision: u64,
    organization_id: String,
    principal_id: String,
    before: Option<String>,
    after: String,
    initiator: InitiatorDto,
    at: u64,
}

pub(super) fn name_of(registry: &Registry, principal: &str) -> Option<PersonName> {
    registry
        .principals
        .iter()
        .find(|each| each.id == principal)
        .and_then(|each| each.display_name.clone())
        .and_then(|name| PersonName::new(name).ok())
}

pub(super) fn in_organization(registry: &Registry, organization: &str, principal: &str) -> bool {
    registry.memberships.iter().any(|membership| {
        membership.organization_id == organization
            && membership.principal_id == principal
            && membership.state == MembershipStateDto::Active
    })
}

pub(super) fn give_first_name(
    registry: &mut Registry,
    organization: &str,
    principal: &str,
    name: &PersonName,
    at: u64,
) -> bool {
    let Some(held) = registry
        .principals
        .iter_mut()
        .find(|each| each.id == principal && each.kind == PrincipalKindDto::Human)
        .filter(|each| each.display_name.is_none())
    else {
        return false;
    };
    held.display_name = Some(name.as_str().to_owned());
    let sequence = registry
        .person_renames
        .last()
        .map_or(1, |last| last.sequence + 1);
    registry.person_renames.push(StoredPersonRename {
        sequence,
        revision: registry.revision,
        organization_id: organization.to_owned(),
        principal_id: principal.to_owned(),
        before: None,
        after: name.as_str().to_owned(),
        initiator: InitiatorDto::Principal {
            id: principal.to_owned(),
        },
        at,
    });
    let overflow = registry
        .person_renames
        .len()
        .saturating_sub(KEPT_PERSON_RENAMES);
    registry.person_renames.drain(..overflow);
    true
}

pub(super) fn check_new(principal: &PrincipalInputDto) -> Result<(), LocalStoreError> {
    let named = principal
        .display_name
        .as_ref()
        .is_some_and(|name| PersonName::new(name.clone()).is_ok());
    match (
        principal.kind == PrincipalKindDto::Human,
        &principal.display_name,
    ) {
        (true, _) if !named => Err(LocalStoreError::NameRequired),
        (false, Some(_)) => Err(LocalStoreError::Conflict),
        _ => Ok(()),
    }
}

pub(super) fn same_principal(held: &PrincipalInputDto, asked: &PrincipalInputDto) -> bool {
    held.id == asked.id
        && held.kind == asked.kind
        && asked
            .display_name
            .as_ref()
            .is_none_or(|name| held.display_name.as_ref() == Some(name))
}

pub(super) fn admit_principal(
    registry: &mut Registry,
    principal: PrincipalInputDto,
) -> Result<(), LocalStoreError> {
    match registry
        .principals
        .iter()
        .find(|each| each.id == principal.id)
    {
        Some(held) if same_principal(held, &principal) => Ok(()),
        Some(_) => Err(LocalStoreError::Conflict),
        None => {
            check_new(&principal)?;
            registry.principals.push(principal);
            Ok(())
        }
    }
}

pub(super) fn validate_people(registry: &Registry) -> Result<(), CredentialRegistryFault> {
    let invalid = || CredentialRegistryFault::InvalidState(RegistryInvariant::PrincipalKind);
    for principal in &registry.principals {
        if let Some(name) = &principal.display_name {
            if principal.kind != PrincipalKindDto::Human || PersonName::new(name.clone()).is_err() {
                return Err(invalid());
            }
        }
    }
    let mut sequence = 0;
    for rename in &registry.person_renames {
        let principal = registry
            .principals
            .iter()
            .find(|each| each.id == rename.principal_id)
            .ok_or_else(invalid)?;
        if principal.kind != PrincipalKindDto::Human
            || rename.sequence <= sequence
            || rename.revision > registry.revision
            || PersonName::new(rename.after.clone()).is_err()
        {
            return Err(invalid());
        }
        sequence = rename.sequence;
    }
    Ok(())
}

impl PeopleStore {
    fn rename_in_slot(
        &self,
        request: PersonRenameRequest,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<u64, PersonAdminError> {
        let current = slot.as_ref().ok_or(PersonAdminError::Unavailable)?;
        if current.revision != request.base_revision {
            return Err(PersonAdminError::RevisionConflict {
                revision: current.revision,
            });
        }
        let organization = request.organization.as_str();
        if !in_organization(current, organization, request.initiator.as_str())
            || !in_organization(current, organization, request.person.as_str())
        {
            return Err(PersonAdminError::NotFound);
        }
        let mut registry = current.clone();
        let principal = registry
            .principals
            .iter_mut()
            .find(|each| each.id == request.person.as_str())
            .filter(|each| each.kind == PrincipalKindDto::Human)
            .ok_or(PersonAdminError::NotFound)?;
        let before = principal
            .display_name
            .replace(request.name.as_str().to_owned());
        registry.revision = registry
            .revision
            .checked_add(1)
            .ok_or(PersonAdminError::Capacity)?;
        let sequence = registry
            .person_renames
            .last()
            .map_or(1, |last| last.sequence + 1);
        registry.person_renames.push(StoredPersonRename {
            sequence,
            revision: registry.revision,
            organization_id: organization.to_owned(),
            principal_id: request.person.as_str().to_owned(),
            before,
            after: request.name.as_str().to_owned(),
            initiator: InitiatorDto::Principal {
                id: request.initiator.as_str().to_owned(),
            },
            at: request.at,
        });
        let overflow = registry
            .person_renames
            .len()
            .saturating_sub(KEPT_PERSON_RENAMES);
        registry.person_renames.drain(..overflow);
        self.file.persist(&registry).map_err(|error| match error {
            LocalStoreError::Capacity => PersonAdminError::Capacity,
            _ => PersonAdminError::Unavailable,
        })?;
        let revision = registry.revision;
        **slot = Some(registry.clone());
        self.file
            .publish_snapshot(registry)
            .map_err(|_| PersonAdminError::Unavailable)?;
        self.file.publish_revision(revision);
        Ok(revision)
    }
}

impl PersonAdmin for PeopleStore {
    fn rename<'a>(&'a self, request: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async move {
            let mut slot = self
                .file
                .waited_slot()
                .await
                .map_err(|_| PersonAdminError::Unavailable)?;
            self.rename_in_slot(request, &mut slot)
        })
    }

    fn names<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        Box::pin(async move {
            self.file
                .with_published_registry(|registry| {
                    Ok(people
                        .iter()
                        .filter(|person| {
                            registry.memberships.iter().any(|membership| {
                                membership.organization_id == organization.as_str()
                                    && membership.principal_id == person.as_str()
                            })
                        })
                        .filter_map(|person| {
                            name_of(registry, person.as_str()).map(|name| (person.clone(), name))
                        })
                        .collect())
                })
                .map_err(|_| PersonAdminError::Unavailable)
        })
    }
}

#[cfg(test)]
#[path = "people_tests.rs"]
mod tests;
