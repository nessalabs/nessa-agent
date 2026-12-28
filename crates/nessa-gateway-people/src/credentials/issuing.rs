use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_auth::{
    application::credential_admin::CredentialIssuePurpose,
    application::credential_admin::IssueCredentialOutcome,
    application::credential_admin::IssueCredentialRequest,
    application::credential_admin::IssueWindowRequest,
    application::credential_admin::ListCredentialsRequest,
};
use nessa_contract_people::methods::{
    CredentialsIssue, CredentialsIssueAnswer, CredentialsIssueForWindow, CredentialsList,
};
use nessa_contract_people::methods::{
    CredentialsIssueError, CredentialsIssueForWindowError, CredentialsListError,
};
use nessa_contract_people::{
    limits::MAX_LISTED_CREDENTIALS,
    shapes::{
        CredentialsIssueForWindowParams, CredentialsIssueParams, CredentialsIssueResult,
        CredentialsListParams, CredentialsListResult, IssuedCredentialResult, MembershipState,
        PrincipalKind, ProductCredentialMetadata,
    },
};
use nessa_gateway_frame::{page, Caller, Handle, Refused};
use nessa_host_core::client::{host_client_credential_prefix, valid_client_key};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use serde::Serialize;
use uuid::Uuid;

use super::refusals::FromCredentials;
use super::shapes::{credential_metadata, grant_input, membership_input, principal_input};
use super::{invalid, CredentialsArea, MOST_REQUEST_ID_BYTES};

const LAST_SAFE_SECOND: u64 = 9_007_199_254_740_991;

#[async_trait]
impl Handle<CredentialsIssue> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialsIssueParams,
    ) -> Result<CredentialsIssueAnswer, Refused<CredentialsIssueError>> {
        let admin = self.admin()?;
        let now = self.clock.unix_seconds();
        let ends = params.expires_at_seconds;
        if params.request_id.is_empty()
            || params.request_id.len() > MOST_REQUEST_ID_BYTES
            || params.membership.organization_id != caller.organization().as_str()
            || params.membership.principal_id != params.principal.id
            || params.membership.state != MembershipState::Active
            || ends.is_some_and(|ends| ends <= now || ends > LAST_SAFE_SECOND)
            || params.grants.is_empty()
        {
            return Err(invalid());
        }
        let is_a_person = params.principal.kind == PrincipalKind::Human;
        let request = IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: params.request_id,
            issuer_principal_id: caller.principal().as_str().to_owned(),
            credential_id: format!("credential-{}", Uuid::new_v4()),
            principal: principal_input(params.principal),
            membership: membership_input(params.membership),
            audience_id: self.audience.as_str().to_owned(),
            issued_at: now,
            expires_at: ends,
            grants: params.grants.into_iter().map(grant_input).collect(),
        };
        let issued = admin.issue(request).await;
        match issued.map_err(CredentialsIssueError::asked)? {
            IssueCredentialOutcome::ExistingSecretUnavailable { metadata, .. } => {
                let existing = CredentialsIssueResult {
                    credential: credential_metadata(metadata),
                    secret_unavailable: true,
                };
                Ok(CredentialsIssueAnswer::CredentialsIssueResult(existing))
            }
            issued => {
                if let Some(linked) = self.linked.as_ref().filter(|_| is_a_person) {
                    let _ = linked.link.publish(linked.registry.as_ref()).await;
                }
                let issued = delivered(issued)?;
                Ok(CredentialsIssueAnswer::IssuedCredentialResult(issued))
            }
        }
    }
}

#[async_trait]
impl Handle<CredentialsIssueForWindow> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialsIssueForWindowParams,
    ) -> Result<IssuedCredentialResult, Refused<CredentialsIssueForWindowError>> {
        let unavailable = CredentialsIssueForWindowError::CredentialStoreUnavailable;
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
        delivered(issued.map_err(CredentialsIssueForWindowError::asked)?)
    }
}

fn delivered<E: FromCredentials>(
    issued: IssueCredentialOutcome,
) -> Result<IssuedCredentialResult, Refused<E>> {
    let IssueCredentialOutcome::Issued {
        metadata, evidence, ..
    } = issued
    else {
        return Err(Refused::maybe_done(E::UNAVAILABLE));
    };
    let secret = String::from_utf8(evidence.expose_bytes().to_vec());
    Ok(IssuedCredentialResult {
        credential: credential_metadata(metadata),
        secret: secret.map_err(|_| Refused::maybe_done(E::UNAVAILABLE))?,
    })
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    credential: ProductCredentialMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    outdated: Option<String>,
}

#[async_trait]
impl Handle<CredentialsList> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: CredentialsListParams,
    ) -> Result<CredentialsListResult, Refused<CredentialsListError>> {
        let admin = self.admin()?;
        let after = params.after.as_deref();
        if after.is_some_and(|after| CredentialId::new(after).is_err()) {
            return Err(invalid());
        }
        let request = ListCredentialsRequest {
            organization_id: caller.organization().as_str().to_owned(),
        };
        let kept = admin.list(request).await;
        let kept = kept.map_err(CredentialsListError::asked)?;
        let rows = kept.credentials.into_iter().map(|credential| {
            let id = credential.id.clone();
            let outdated = kept.outdated.contains(&id).then(|| id.clone());
            (
                id,
                Row {
                    credential: credential_metadata(credential),
                    outdated,
                },
            )
        });
        let page = page(
            rows.collect(),
            after,
            MAX_LISTED_CREDENTIALS,
            LISTED_ROOM_BYTES,
        );
        let (rows, next) = page.ok_or(Refused::Shared(SharedRefusal::TooLarge))?;
        let outdated: Vec<_> = rows.iter().filter_map(|row| row.outdated.clone()).collect();
        Ok(CredentialsListResult {
            items: rows.into_iter().map(|row| row.credential).collect(),
            outdated: (!outdated.is_empty()).then_some(outdated),
            next,
        })
    }
}
