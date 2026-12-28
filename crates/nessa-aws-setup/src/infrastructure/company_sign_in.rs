use crate::application::{CompanySignIns, StackError};
use crate::domain::{is_client_id, is_issuer, same_issuer, CompanySignIn};
use async_trait::async_trait;
use nessa_auth::adapters::oidc::{discovery_url, Discovery, DISCOVERY};
use std::time::Duration;

const MAX_ANSWER_BYTES: usize = 256 * 1024;

pub struct OpenIdSignIns {
    client: reqwest::Client,
    stand_in: Option<String>,
}

fn unusable(why: String) -> StackError {
    StackError::Unavailable(why)
}

impl OpenIdSignIns {
    pub fn new(call_timeout: Duration, stand_in: Option<String>) -> Result<Self, StackError> {
        nessa_aws::install_tls_backend();
        reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(10)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(|client| Self { client, stand_in })
            .map_err(|error| unusable(format!("http client: {error}")))
    }

    async fn says(&self, issuer: &str) -> Option<String> {
        let asked = match &self.stand_in {
            Some(endpoint) => format!("{endpoint}{DISCOVERY}"),
            None => discovery_url(issuer),
        };
        let mut answer = self.client.get(asked).send().await.ok()?;
        if answer.status() != reqwest::StatusCode::OK {
            return None;
        }
        let mut body = Vec::new();
        while let Some(part) = answer.chunk().await.ok()? {
            if body.len() + part.len() > MAX_ANSWER_BYTES {
                return None;
            }
            body.extend_from_slice(&part);
        }
        Discovery::read(&body)
            .filter(Discovery::signs_people_in)
            .map(|discovery| discovery.issuer)
    }
}

#[async_trait]
impl CompanySignIns for OpenIdSignIns {
    async fn checked(&self, sign_in: &CompanySignIn) -> Result<CompanySignIn, StackError> {
        let typed = &sign_in.issuer;
        if !is_issuer(typed) {
            return Err(unusable(
                "The sign-in address has to start with https:// and hold no spaces or question mark."
                    .to_owned(),
            ));
        }
        if !is_client_id(&sign_in.client_id) {
            return Err(unusable(
                "The client id has characters a client id can't have.".to_owned(),
            ));
        }
        let says = self.says(typed).await.ok_or_else(|| {
            unusable(format!(
                "Nessa found no sign-in at {typed}. Check the address."
            ))
        })?;
        if !same_issuer(typed, &says) || !is_issuer(&says) {
            let named = if is_issuer(&says) {
                format!("names another address: {says}")
            } else {
                "is not one company's own".to_owned()
            };
            return Err(unusable(format!(
                "The sign-in at {typed} {named}. Use the address of your company's sign-in."
            )));
        }
        Ok(CompanySignIn {
            issuer: says,
            client_id: sign_in.client_id.clone(),
        })
    }
}
