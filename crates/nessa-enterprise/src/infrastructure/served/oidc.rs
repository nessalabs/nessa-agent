use crate::application::{AdminSessions, SessionRefused};
use crate::domain::{Binding, ClientId, IdentitySource, Issuer, Subject};
use async_trait::async_trait;
use nessa_auth::application::identity_verifier::PresentedToken;
use nessa_auth::application::ports::AccessError;
use nessa_auth::{
    adapters::oidc::EmailTrust, adapters::oidc::JsonFetch, adapters::oidc::OidcSettings,
    adapters::oidc::OidcVerifier, adapters::oidc::Tenancy,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MAX_ADMIN_SESSION_AGE_SECS: u64 = 10 * 60;

pub struct OidcAdminSessions {
    fetch: Arc<dyn JsonFetch>,
    verifiers: Mutex<HashMap<(String, String), Arc<OidcVerifier>>>,
}

impl OidcAdminSessions {
    pub fn new(fetch: Arc<dyn JsonFetch>) -> Self {
        Self {
            fetch,
            verifiers: Mutex::new(HashMap::new()),
        }
    }

    fn verifier_for(&self, issuer: &str, client: &str) -> Arc<OidcVerifier> {
        let key = (issuer.to_owned(), client.to_owned());
        let mut map = self
            .verifiers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Arc::clone(map.entry(key).or_insert_with(|| {
            let settings = OidcSettings {
                issuer: issuer.to_owned(),
                client_id: client.to_owned(),
                audience: String::new(),
                token_audience: client.to_owned(),
                scopes: vec!["openid".to_owned()],
                authorize_parameters: Vec::new(),
                presented_token: PresentedToken::IdToken,
                tenancy: Tenancy::WholeIssuer {
                    organization: "enterprise-admin".to_owned(),
                },
                role_claim: None,
                admin_role: String::new(),
                name_claims: Vec::new(),
                email_trust: EmailTrust::None,
            };
            Arc::new(OidcVerifier::new(settings, Arc::clone(&self.fetch)))
        }))
    }
}

#[async_trait]
impl AdminSessions for OidcAdminSessions {
    async fn verify(
        &self,
        source: &IdentitySource,
        token: &str,
        nonce: &str,
        now_ms: u64,
    ) -> Result<Binding, SessionRefused> {
        let verifier = self.verifier_for(source.issuer.as_str(), source.client.as_str());
        let now_secs = now_ms / 1000;
        let identity = verifier
            .verify_id_token_with_nonce(token, nonce, MAX_ADMIN_SESSION_AGE_SECS, now_secs)
            .await
            .map_err(|error| match error {
                AccessError::Unavailable => SessionRefused::Unavailable,
                _ => SessionRefused::Invalid,
            })?;
        let issuer = Issuer::new(identity.issuer).map_err(|_| SessionRefused::Invalid)?;
        let client = ClientId::new(source.client.as_str()).map_err(|_| SessionRefused::Invalid)?;
        let subject = Subject::new(identity.subject).map_err(|_| SessionRefused::Invalid)?;
        Ok(Binding {
            issuer,
            client,
            subject,
        })
    }
}
