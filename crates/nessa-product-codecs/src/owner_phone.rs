use nessa_auth_pairing::{
    domain::pairing::ConsentClass, domain::pairing::DeviceKey, domain::pairing::OwnerPhoneContext,
    domain::pairing::OwnerPhoneRequest, domain::pairing::OwnerPhoneRequestId,
    domain::pairing::OwnerPhoneSource,
};
use nessa_auth_ports::{
    domain::AudienceId, domain::CredentialId, domain::MembershipId, domain::OrganizationId,
    domain::PrincipalId, domain::Resource, domain::ResourceId,
};
use nessa_contract_machines::shapes::{
    PhoneConsent, PhoneDiscovery, PhoneOriginal, PhoneOwnerSource,
};
use nessa_product_values::shapes::{ProductGrant, ProductResource};
use std::net::SocketAddr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneDtoError {
    Length,
    Octet,
    Source,
    Endpoint,
    Original,
    Consent,
}
pub fn octets<const N: usize>(value: &[u64]) -> Result<[u8; N], PhoneDtoError> {
    if value.len() != N {
        return Err(PhoneDtoError::Length);
    }
    let mut bytes = [0; N];
    for (output, input) in bytes.iter_mut().zip(value) {
        *output = u8::try_from(*input).map_err(|_| PhoneDtoError::Octet)?;
    }
    Ok(bytes)
}
fn public_bytes(bytes: &[u8]) -> Vec<u64> {
    bytes.iter().copied().map(u64::from).collect()
}
fn canonical_consent(resource: &Resource) -> Result<PhoneConsent, PhoneDtoError> {
    let class = ConsentClass::OwnerPhoneReadWrite;
    let grants = class
        .grants(resource.clone())
        .map_err(|_| PhoneDtoError::Consent)?
        .into_iter()
        .map(|grant| ProductGrant {
            action: grant.action().as_str().to_owned(),
            resource: ProductResource {
                organization_id: grant.resource().organization_id().as_str().to_owned(),
                id: grant.resource().id().as_str().to_owned(),
            },
        })
        .collect();
    Ok(PhoneConsent {
        class: class.as_str().to_owned(),
        grants,
    })
}
fn same_consent(left: &PhoneConsent, right: &PhoneConsent) -> bool {
    left.class == right.class
        && left.grants.len() == right.grants.len()
        && left.grants.iter().zip(&right.grants).all(|(left, right)| {
            left.action == right.action
                && left.resource.organization_id == right.resource.organization_id
                && left.resource.id == right.resource.id
        })
}
pub fn discovery(
    source: &OwnerPhoneSource,
    endpoint: SocketAddr,
    pin: [u8; 44],
) -> Result<PhoneDiscovery, PhoneDtoError> {
    OwnerPhoneRequest::validate_endpoint(endpoint).map_err(|_| PhoneDtoError::Endpoint)?;
    Ok(PhoneDiscovery {
        source: PhoneOwnerSource {
            owner_id: source.owner().as_str().to_owned(),
            organization_id: source.resource().organization_id().as_str().to_owned(),
            membership_id: source.membership().as_str().to_owned(),
            audience: source.audience().as_str().to_owned(),
            credential_id: source.credential().as_str().to_owned(),
            resource_id: source.resource().id().as_str().to_owned(),
        },
        native_endpoint: endpoint.to_string(),
        gateway_key: public_bytes(&pin),
        consent: canonical_consent(source.resource())?,
    })
}
pub fn original(request: &OwnerPhoneRequest) -> Result<PhoneOriginal, PhoneDtoError> {
    Ok(PhoneOriginal {
        request_id: public_bytes(request.id().bytes()),
        discovery: discovery(request.source(), request.endpoint(), *request.gateway_pin())?,
        device_key: *request.device_key().bytes(),
    })
}
pub fn context(discovery: PhoneDiscovery) -> Result<OwnerPhoneContext, PhoneDtoError> {
    let source = discovery.source;
    let resource = Resource::new(
        OrganizationId::new(source.organization_id).map_err(|_| PhoneDtoError::Source)?,
        ResourceId::new(source.resource_id).map_err(|_| PhoneDtoError::Source)?,
    );
    let source = OwnerPhoneSource::new(
        PrincipalId::new(source.owner_id).map_err(|_| PhoneDtoError::Source)?,
        MembershipId::new(source.membership_id).map_err(|_| PhoneDtoError::Source)?,
        AudienceId::new(source.audience).map_err(|_| PhoneDtoError::Source)?,
        CredentialId::new(source.credential_id).map_err(|_| PhoneDtoError::Source)?,
        resource,
    )
    .map_err(|_| PhoneDtoError::Source)?;
    let canonical = canonical_consent(source.resource())?;
    if !same_consent(&discovery.consent, &canonical) {
        return Err(PhoneDtoError::Consent);
    }
    let endpoint = discovery
        .native_endpoint
        .parse::<SocketAddr>()
        .map_err(|_| PhoneDtoError::Endpoint)?;
    OwnerPhoneContext::new(source, octets(&discovery.gateway_key)?, endpoint)
        .map_err(|_| PhoneDtoError::Endpoint)
}
pub fn request(value: PhoneOriginal) -> Result<OwnerPhoneRequest, PhoneDtoError> {
    context(value.discovery)?
        .request(
            OwnerPhoneRequestId::new(octets(&value.request_id)?)
                .map_err(|_| PhoneDtoError::Original)?,
            DeviceKey::new(value.device_key),
        )
        .map_err(|_| PhoneDtoError::Original)
}

#[cfg(test)]
#[path = "../tests/codecs/owner_phone.rs"]
mod tests;
