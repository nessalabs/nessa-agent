use async_trait::async_trait;
use nessa_auth::application::credential_admin::{
    CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest, IssueWindowRequest,
    ListCredentialsRequest,
};
use nessa_auth::application::dto::{MembershipStateDto, PrincipalKindDto};
use nessa_auth::domain::CredentialId;
use nessa_gateway_frame::{page, Caller, Handle, Refused};
use nessa_host_core::client::{host_client_credential_prefix, valid_client_key};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{
    CredentialIssueParams, CredentialIssueWindowParams, CredentialListParams, CredentialListResult,
    ExistingCredentialResult, IssuedCredentialResult, MAX_LISTED_CREDENTIALS,
};
use nessa_protocol::product::methods::{
    CredentialIssue, CredentialIssueAnswer, CredentialIssueError, CredentialIssueWindow,
    CredentialIssueWindowError, CredentialList, CredentialListError,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use uuid::Uuid;

use super::refusals::FromCredentials;
use super::{invalid, CredentialsArea, MOST_REQUEST_ID_BYTES};

const LAST_SAFE_SECOND: u64 = 9_007_199_254_740_991;

#[async_trait]
impl Handle<CredentialIssue> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialIssueParams,
    ) -> Result<CredentialIssueAnswer, Refused<CredentialIssueError>> {
        let admin = self.admin()?;
        let now = self.clock.unix_seconds();
        let ends = params.expires_at;
        if params.request_id.is_empty()
            || params.request_id.len() > MOST_REQUEST_ID_BYTES
            || params.membership.organization_id != caller.organization().as_str()
            || params.membership.principal_id != params.principal.id
            || params.membership.state != MembershipStateDto::Active
            || ends.is_some_and(|ends| ends <= now || ends > LAST_SAFE_SECOND)
            || params.grants.is_empty()
        {
            return Err(invalid());
        }
        let is_a_person = params.principal.kind == PrincipalKindDto::Human;
        let request = IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: params.request_id,
            issuer_principal_id: caller.principal().as_str().to_owned(),
            credential_id: format!("credential-{}", Uuid::new_v4()),
            principal: params.principal,
            membership: params.membership,
            audience_id: self.audience.as_str().to_owned(),
            issued_at: now,
            expires_at: ends,
            grants: params.grants,
        };
        let issued = admin.issue(request).await;
        match issued.map_err(CredentialIssueError::asked)? {
            IssueCredentialOutcome::ExistingSecretUnavailable { metadata, .. } => {
                let existing = ExistingCredentialResult {
                    credential: metadata,
                    secret_unavailable: true,
                };
                Ok(CredentialIssueAnswer::ExistingCredentialResult(existing))
            }
            issued => {
                if let Some(linked) = self.linked.as_ref().filter(|_| is_a_person) {
                    let _ = linked.link.publish(linked.registry.as_ref()).await;
                }
                let issued = delivered(issued)?;
                Ok(CredentialIssueAnswer::IssuedCredentialResult(issued))
            }
        }
    }
}

#[async_trait]
impl Handle<CredentialIssueWindow> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialIssueWindowParams,
    ) -> Result<IssuedCredentialResult, Refused<CredentialIssueWindowError>> {
        let unavailable = CredentialIssueWindowError::CredentialStoreUnavailable;
        let windows = self.windows.as_ref().ok_or(Refused::Because(unavailable))?;
        if !valid_client_key(&params.client) {
            return Err(invalid());
        }
        let prefix = host_client_credential_prefix(&params.client);
        let request = IssueWindowRequest {
            credential_id: format!("{prefix}{}", Uuid::new_v4()),
            minter_credential_id: caller.credential().as_str().to_owned(),
            lifetime_seconds: None,
        };
        let issued = windows.issue_window(request).await;
        delivered(issued.map_err(CredentialIssueWindowError::asked)?)
    }
}

fn delivered<E: FromCredentials>(
    issued: IssueCredentialOutcome,
) -> Result<IssuedCredentialResult, Refused<E>> {
    let IssueCredentialOutcome::Issued {
        metadata, evidence, ..
    } = issued
    else {
        return Err(Refused::Unknown(E::UNAVAILABLE));
    };
    let secret = String::from_utf8(evidence.expose_bytes().to_vec());
    Ok(IssuedCredentialResult {
        credential: metadata,
        secret: secret.map_err(|_| Refused::Unknown(E::UNAVAILABLE))?,
    })
}

#[async_trait]
impl Handle<CredentialList> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialListParams,
    ) -> Result<CredentialListResult, Refused<CredentialListError>> {
        let admin = self.admin()?;
        let after = params.after.as_deref();
        if after.is_some_and(|after| CredentialId::new(after).is_err()) {
            return Err(invalid());
        }
        let request = ListCredentialsRequest {
            organization_id: caller.organization().as_str().to_owned(),
        };
        let kept = admin.list(request).await;
        let kept = kept.map_err(CredentialListError::asked)?;
        let rows = kept.into_iter().map(|row| (row.id.clone(), row)).collect();
        let page = page(rows, after, MAX_LISTED_CREDENTIALS, LISTED_ROOM_BYTES);
        let (credentials, next) = page.ok_or(Refused::Shared(SharedRefusal::TooLarge))?;
        Ok(CredentialListResult { credentials, next })
    }
}
