use async_trait::async_trait;
use nessa_auth::application::org_offers::SealedStatement;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{
    OrganizationAttestGateway, OrganizationAttestGatewayError, OrganizationAttestGuest,
    OrganizationAttestGuestError, OrganizationListKeys, OrganizationListKeysError,
};
use nessa_contract_people::shapes::{
    OrganizationAttestGatewayParams, OrganizationAttestGuestParams, OrganizationListKeysResult,
    OrganizationStatementResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use super::{key, AttestArea};

impl AttestArea {
    fn statement(&self, sealed: SealedStatement) -> OrganizationStatementResult {
        OrganizationStatementResult {
            statement: sealed.statement,
            until_ms: sealed.until_ms,
            server_now_ms: self.clock.unix_milliseconds(),
        }
    }
}

#[async_trait]
impl Handle<OrganizationListKeys> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<OrganizationListKeysResult, Refused<OrganizationListKeysError>> {
        let keys = self.attest.keys(caller.organization());
        Ok(OrganizationListKeysResult {
            organization_id: keys.organization.as_str().to_owned(),
            organization_name: keys.name,
            items: keys.keys.iter().map(DeviceKey::hex).collect(),
            relay: keys.relay,
        })
    }
}

#[async_trait]
impl Handle<OrganizationAttestGateway> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OrganizationAttestGatewayParams,
    ) -> Result<OrganizationStatementResult, Refused<OrganizationAttestGatewayError>> {
        let gateway = key(&params.gateway_key)?;
        let proof = signature(&params.proof);
        let proof = proof.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let (organization, principal) = (caller.organization(), caller.principal());
        let sealed = self
            .attest
            .attest_gateway(
                organization,
                principal,
                gateway,
                params.proved_at_ms,
                &proof,
            )
            .await?;
        Ok(self.statement(sealed))
    }
}

#[async_trait]
impl Handle<OrganizationAttestGuest> for AttestArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OrganizationAttestGuestParams,
    ) -> Result<OrganizationStatementResult, Refused<OrganizationAttestGuestError>> {
        let (gateway, guest) = (key(&params.gateway_key)?, key(&params.guest_key)?);
        let (organization, principal) = (caller.organization(), caller.principal());
        let sealed = self
            .attest
            .attest_session(organization, principal, gateway, guest)
            .await?;
        Ok(self.statement(sealed))
    }
}

fn signature(hex: &str) -> Option<[u8; 64]> {
    if hex.len() != 128 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..64)
        .map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).ok())
        .collect();
    bytes?.try_into().ok()
}
