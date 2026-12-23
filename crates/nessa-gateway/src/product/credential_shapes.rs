use nessa_auth::application::dto::{
    CredentialGrantDto, CredentialMetadataDto, MembershipInputDto, MembershipRoleDto,
    MembershipStateDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::domain::Grant;
use nessa_contract_people::shapes::{
    MembershipRole, MembershipState, PrincipalKind, ProductCredentialMetadata, ProductMembership,
    ProductPrincipal,
};
use nessa_product_values::shapes::{ProductGrant, ProductResource};

pub(super) fn principal_input(principal: ProductPrincipal) -> PrincipalInputDto {
    PrincipalInputDto {
        id: principal.id,
        kind: match principal.kind {
            PrincipalKind::Human => PrincipalKindDto::Human,
            PrincipalKind::Integration => PrincipalKindDto::Integration,
            PrincipalKind::Agent => PrincipalKindDto::Agent,
            PrincipalKind::Gateway => PrincipalKindDto::Gateway,
        },
        display_name: principal.display_name,
    }
}

pub(super) fn membership_input(membership: ProductMembership) -> MembershipInputDto {
    MembershipInputDto {
        id: membership.id,
        principal_id: membership.principal_id,
        organization_id: membership.organization_id,
        role: match membership.role {
            MembershipRole::Admin => MembershipRoleDto::Admin,
            MembershipRole::Member => MembershipRoleDto::Member,
        },
        state: match membership.state {
            MembershipState::Active => MembershipStateDto::Active,
            MembershipState::Disabled => MembershipStateDto::Disabled,
        },
    }
}

pub(super) fn grant_input(grant: ProductGrant) -> CredentialGrantDto {
    CredentialGrantDto {
        action: grant.action,
        resource: ResourceDto {
            organization_id: grant.resource.organization_id,
            id: grant.resource.id,
        },
    }
}

pub(super) fn product_grant(grant: &Grant) -> ProductGrant {
    ProductGrant {
        action: grant.action().as_str().to_owned(),
        resource: ProductResource {
            organization_id: grant.resource().organization_id().as_str().to_owned(),
            id: grant.resource().id().as_str().to_owned(),
        },
    }
}

pub(super) fn credential_metadata(metadata: CredentialMetadataDto) -> ProductCredentialMetadata {
    ProductCredentialMetadata {
        id: metadata.id,
        principal_id: metadata.principal_id,
        organization_id: metadata.organization_id,
        audience_id: metadata.audience_id,
        issued_at: metadata.issued_at,
        expires_at: metadata.expires_at,
        revoked_at: metadata.revoked_at,
        grants: metadata
            .grants
            .into_iter()
            .map(|grant| ProductGrant {
                action: grant.action,
                resource: ProductResource {
                    organization_id: grant.resource.organization_id,
                    id: grant.resource.id,
                },
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../tests/product/credential_shapes.rs"]
mod tests;
