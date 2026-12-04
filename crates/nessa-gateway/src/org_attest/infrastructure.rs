use super::application::OrgSeal;
use nessa_auth::{
    adapters::{
        org_statement::{seal, StatementSigner},
        pairing::verify_gateway_proof,
    },
    domain::{org_statement::OrgStatement, pairing::DeviceKey, OrganizationId, PrincipalId},
};
use std::sync::Arc;

pub struct SignerSeal(pub Arc<dyn StatementSigner>);

impl OrgSeal for SignerSeal {
    fn key(&self) -> DeviceKey {
        self.0.public_key()
    }

    fn seal(&self, statement: &OrgStatement) -> Option<String> {
        seal(statement, self.0.as_ref()).ok()
    }

    fn proves_gateway(
        &self,
        gateway: &DeviceKey,
        organization: &OrganizationId,
        person: &PrincipalId,
        proved_at_ms: u64,
        proof: &[u8; 64],
    ) -> bool {
        verify_gateway_proof(gateway.bytes(), organization, person, proved_at_ms, proof)
    }
}
