use nessa_auth_pairing::{domain::pairing::DeviceKey, domain::pairing::PublicIntent};
use nessa_auth_ports::domain::CredentialId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NotCurrentEvidence {
    pub(crate) grantor: DeviceKey,
    pub(crate) intent: PublicIntent,
    pub(crate) credential: CredentialId,
}
impl NotCurrentEvidence {
    pub(crate) fn matching_grantor(
        grantor: DeviceKey,
        intent: PublicIntent,
        credential: CredentialId,
    ) -> Self {
        Self {
            grantor,
            intent,
            credential,
        }
    }

    pub(crate) fn belongs_to(
        &self,
        grantor: DeviceKey,
        intent: PublicIntent,
        active: Option<&CredentialId>,
        revoked: bool,
    ) -> bool {
        self.grantor == grantor
            && self.intent == intent
            && match active {
                Some(credential) => credential == &self.credential && !revoked,
                None => revoked,
            }
    }
}
