mod issuing;
mod login_code;
mod refusals;
mod revoking;
mod shapes;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::{
    application::credential_admin::CredentialAdmin,
    application::credential_admin::WindowCredentials,
};
use nessa_auth::{application::ports::AccessReader, application::ports::Clock};
use nessa_auth::{domain::AudienceId, domain::CredentialId};
use nessa_contract_people::methods::{
    CredentialsCreateLoginCode, CredentialsIssue, CredentialsIssueForWindow, CredentialsList,
    CredentialsRevoke,
};
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_gateway_frame::{Refused, Routes};
use nessa_product_values::SharedRefusal;

use refusals::FromCredentials;

pub struct MintedCode {
    pub code: String,
    pub expires_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMinted {
    TooMany,
    Unavailable,
}

pub struct Withdrawn<'a> {
    pub withdrew: bool,
    pub no_claim_until_dropped: Box<dyn Send + 'a>,
}

#[async_trait]
pub trait BrowserLoginCodes: Send + Sync {
    fn mint(&self, credential: &str, by: &CredentialId, now: u64) -> Result<MintedCode, NotMinted>;

    async fn withdraw(&self, credential: &CredentialId, by: &CredentialId) -> Withdrawn<'_>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StillKept;

pub trait TunnelSecrets: Send + Sync {
    fn revoke(&self, credential: &CredentialId, by: &str) -> Result<(), StillKept>;
}

pub struct CredentialsArea {
    pub admin: Option<Arc<dyn CredentialAdmin>>,
    pub windows: Option<Arc<dyn WindowCredentials>>,
    pub access: Arc<dyn AccessReader>,
    pub audience: AudienceId,
    pub login_codes: Arc<dyn BrowserLoginCodes>,
    pub tunnel_secrets: Option<Arc<dyn TunnelSecrets>>,
    pub linked: Option<Arc<LinkedOrganization>>,
    pub clock: Arc<dyn Clock>,
}

impl CredentialsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<CredentialsIssue, _>(&area)
            .on::<CredentialsIssueForWindow, _>(&area)
            .on::<CredentialsList, _>(&area)
            .on::<CredentialsRevoke, _>(&area)
            .on::<CredentialsCreateLoginCode, _>(&area)
    }

    fn admin<E: FromCredentials>(&self) -> Result<&dyn CredentialAdmin, Refused<E>> {
        let admin = self.admin.as_deref();
        admin.ok_or(Refused::nothing_done(E::UNAVAILABLE))
    }
}

const MOST_REQUEST_ID_BYTES: usize = 200;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
