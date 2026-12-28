use nessa_auth_ports::{
    application::ports::{
        AccessError, PortFuture, SessionEvidence, SessionVerifier, VerifiedSessionCredential,
    },
    domain::{AudienceId, CredentialId},
};

pub(crate) struct KnownCredential {
    pub(crate) expected_audience: AudienceId,
}

impl SessionVerifier for KnownCredential {
    fn verify_session<'a>(
        &'a self,
        evidence: &'a SessionEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedSessionCredential> {
        let expected = self.expected_audience.clone();
        Box::pin(async move {
            if audience != &expected {
                return Err(AccessError::IdentityMismatch);
            }
            let raw = std::str::from_utf8(evidence.expose_bytes())
                .map_err(|_| AccessError::InvalidCredential)?;
            let credential_id =
                CredentialId::new(raw).map_err(|_| AccessError::InvalidCredential)?;
            Ok(VerifiedSessionCredential { credential_id })
        })
    }
}
