use crate::application::{CompanySignIns, SignInTyped, StackError};
use crate::domain::{CompanySignIn, MisspeltSignIn};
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
    async fn checked(&self, typed: &SignInTyped) -> Result<CompanySignIn, StackError> {
        let company = CompanySignIn::new(&typed.issuer, &typed.client_id)
            .and_then(|company| company.starting(typed.enterprise_name.as_deref()));
        let typed = company.map_err(|misspelt| {
            unusable(
                match misspelt {
                    MisspeltSignIn::Issuer => {
                        "The sign-in address has to start with https:// and hold no spaces or question mark."
                    }
                    MisspeltSignIn::ClientId => {
                        "The client id has characters a client id can't have."
                    }
                    MisspeltSignIn::EnterpriseName => {
                        "The enterprise name has to be one line of at most 64 characters, without a straight apostrophe."
                    }
                }
                .to_owned(),
            )
        })?;
        let asked = typed.issuer();
        let says = self.says(asked).await.ok_or_else(|| {
            unusable(format!(
                "Nessa found no sign-in at {asked}. Check the address."
            ))
        })?;
        let named = match typed.as_the_provider_spells(&says) {
            Ok(named) if named.is_the_same_place(&typed) => return Ok(named),
            Ok(_) => format!("names another address: {says}"),
            Err(_) => "is not one company's own".to_owned(),
        };
        Err(unusable(format!(
            "The sign-in at {asked} {named}. Use the address of your company's sign-in."
        )))
    }
}
