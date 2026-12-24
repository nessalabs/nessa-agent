use async_trait::async_trait;
use nessa_auth::application::credential_admin::RevokeCredentialRequest;
use nessa_auth::application::ports::AccessError;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::methods::CredentialsRevoke;
use nessa_contract_people::methods::CredentialsRevokeError;
use nessa_contract_people::shapes::{CredentialsRevokeParams, CredentialsRevokeResult};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;

use super::refusals::FromCredentials;
use super::{invalid, CredentialsArea, MOST_REQUEST_ID_BYTES};

#[async_trait]
impl Handle<CredentialsRevoke> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialsRevokeParams,
    ) -> Result<CredentialsRevokeResult, Refused<CredentialsRevokeError>> {
        self.admin::<CredentialsRevokeError>()?;
        let request_id = &params.request_id;
        if request_id.trim().is_empty() || request_id.len() > MOST_REQUEST_ID_BYTES {
            return Err(invalid());
        }
        let credential = CredentialId::new(&params.credential_id).map_err(|_| invalid())?;
        let codes = self.login_codes.withdraw(&credential, caller.credential());
        let codes = codes.await;
        let revoked = self.revoke(caller, &credential, params).await;
        revoked.map_err(|refused| match refused {
            Refused::Because(code) if codes.withdrew => Refused::Unknown(code),
            Refused::Shared(code) if codes.withdrew => Refused::UnknownShared(code),
            refused => refused,
        })
    }
}

impl CredentialsArea {
    async fn revoke(
        &self,
        caller: &Caller,
        credential: &CredentialId,
        params: CredentialsRevokeParams,
    ) -> Result<CredentialsRevokeResult, Refused<CredentialsRevokeError>> {
        let kept = self.access.read(credential).await;
        let kept = kept.map_err(|error| {
            Refused::Because(match error {
                AccessError::InvalidCredential => CredentialsRevokeError::CredentialNotFound,
                AccessError::Denied
                | AccessError::CredentialRevoked
                | AccessError::CredentialExpired
                | AccessError::InactiveMembership
                | AccessError::IdentityMismatch
                | AccessError::StaleRevision
                | AccessError::Unavailable => CredentialsRevokeError::CredentialStoreUnavailable,
            })
        })?;
        if kept.credential.organization_id() != caller.organization()
            || kept.credential.audience_id() != &self.audience
        {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let by = caller.principal().as_str();
        let request = RevokeCredentialRequest {
            request_id: params.request_id,
            issuer_principal_id: by.to_owned(),
            credential_id: params.credential_id.clone(),
            revoked_at: self.clock.unix_seconds(),
        };
        let revoked = self.admin()?.revoke(request).await;
        let revoked = revoked.map_err(CredentialsRevokeError::asked)?;
        if let Some(secrets) = &self.tunnel_secrets {
            secrets
                .revoke(credential, by)
                .map_err(|_| Refused::Unknown(CredentialsRevokeError::AuditUnavailable))?;
        }
        Ok(CredentialsRevokeResult {
            credential_id: params.credential_id,
            revision: revoked.revision,
        })
    }
}
