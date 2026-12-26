use super::{AwsDoors, AwsFiles};
use crate::application::StackError;
use crate::domain::{SignInCause, SignedIn, FIRST_REGION};
use async_trait::async_trait;
use nessa_aws::credentials::{expiration_ms, wall_ms};
use nessa_aws::{AwsCredentials, AwsKeys, CredentialsError, SecretValue};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Mutex;

const RENEW_BEFORE_MS: u64 = 5 * 60 * 1000;

pub struct SignedInKeys {
    signed_in: SignedIn,
    region: String,
    files: Arc<AwsFiles>,
    doors: AwsDoors,
    held: Mutex<Option<AwsKeys>>,
}

fn problem(cause: SignInCause) -> StackError {
    match cause {
        SignInCause::Unreachable => StackError::Unavailable("AWS did not answer".to_owned()),
        _ => StackError::SignedOut("You're signed out of AWS. Sign in again.".to_owned()),
    }
}

fn is_fresh(expires_at: Option<&Value>) -> bool {
    expires_at
        .and_then(Value::as_str)
        .and_then(expiration_ms)
        .is_some_and(|at| at > wall_ms().saturating_add(RENEW_BEFORE_MS))
}

fn console_keys(cache: &Value) -> Option<AwsKeys> {
    let field = |name: &str| cache.get("accessToken")?.get(name)?.as_str();
    Some(AwsKeys {
        access_key: field("accessKeyId")?.to_owned(),
        secret_key: SecretValue::new(field("secretAccessKey")?),
        session_token: Some(SecretValue::new(field("sessionToken")?)),
        expires_at_ms: Some(expiration_ms(field("expiresAt")?)?),
    })
}

impl SignedInKeys {
    pub fn new(
        signed_in: SignedIn,
        region: Option<String>,
        files: Arc<AwsFiles>,
        doors: AwsDoors,
    ) -> Self {
        Self {
            signed_in,
            region: region.unwrap_or_else(|| FIRST_REGION.to_owned()),
            files,
            doors,
            held: Mutex::new(None),
        }
    }

    async fn current(&self) -> Result<Value, SignInCause> {
        let expiry = match self.signed_in {
            SignedIn::Console { .. } => "/accessToken/expiresAt",
            SignedIn::IdentityCenter { .. } => "/expiresAt",
        };
        let _renewing = self.files.renewing().await;
        let cache = self
            .files
            .cached(&self.signed_in)
            .await
            .ok_or(SignInCause::Expired)?;
        if is_fresh(cache.pointer(expiry)) {
            return Ok(cache);
        }
        let renewed = match self.signed_in {
            SignedIn::Console { .. } => self.doors.renewed_console(&cache, &self.region).await?,
            SignedIn::IdentityCenter { .. } => self.doors.renewed_center(&cache).await?,
        };
        if let Err(problem) = self.files.keep(&self.signed_in, &renewed.to_string()).await {
            tracing::error!(problem, "a renewed AWS sign-in was not saved");
        }
        Ok(renewed)
    }

    async fn asked(&self) -> Result<AwsKeys, SignInCause> {
        let cache = self.current().await?;
        match &self.signed_in {
            SignedIn::Console { .. } => console_keys(&cache).ok_or(SignInCause::Refused),
            SignedIn::IdentityCenter {
                region,
                account,
                role,
                ..
            } => {
                let access = cache
                    .get("accessToken")
                    .and_then(Value::as_str)
                    .ok_or(SignInCause::Refused)?;
                self.doors.role_keys(region, access, account, role).await
            }
        }
    }

    pub async fn check(&self) -> Result<AwsKeys, StackError> {
        let mut held = self.held.lock().await;
        let good = held.as_ref().filter(|keys| {
            keys.expires_at_ms
                .is_some_and(|at| at > wall_ms().saturating_add(RENEW_BEFORE_MS))
        });
        if let Some(keys) = good {
            return Ok(keys.clone());
        }
        let keys = self.asked().await.map_err(problem)?;
        *held = Some(keys.clone());
        Ok(keys)
    }
}

#[async_trait]
impl AwsCredentials for SignedInKeys {
    async fn keys(&self) -> Result<AwsKeys, CredentialsError> {
        self.check().await.map_err(|error| match error {
            StackError::SignedOut(why)
            | StackError::Denied(why)
            | StackError::Unavailable(why)
            | StackError::Stuck(why) => CredentialsError(why),
        })
    }
}
