use super::statements::OrgSeal;
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::OrganizationId, domain::PrincipalId,
};
use nessa_auth_pairing::{
    adapters::org_statement::seal, adapters::org_statement::StatementSigner,
    adapters::pairing::verify_gateway_proof, domain::pairing::DeviceKey,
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
