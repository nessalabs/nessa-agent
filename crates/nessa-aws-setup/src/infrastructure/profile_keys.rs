use crate::domain::is_profile_name;
use async_trait::async_trait;
use nessa_aws::credentials::{expiration_ms, wall_ms};
use nessa_aws::{AwsCredentials, AwsKeys, CredentialsError, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

const RENEW_BEFORE_MS: u64 = 5 * 60 * 1000;

#[async_trait]
pub trait KeyExport: Send + Sync + 'static {
    async fn export(&self, profile: &str) -> Result<Option<String>, String>;
}

fn exported(text: &str) -> Result<AwsKeys, CredentialsError> {
    let unreadable =
        || CredentialsError::Unavailable("the profile's credentials are unreadable".to_owned());
    let json: serde_json::Value = serde_json::from_str(text).map_err(|_| unreadable())?;
    let field = |name: &str| {
        json.get(name)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
    };
    if json.get("Version").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(unreadable());
    }
    let expires_at_ms = match field("Expiration") {
        Some(text) => Some(expiration_of(text).ok_or_else(unreadable)?),
        None => None,
    };
    Ok(AwsKeys {
        access_key: field("AccessKeyId").ok_or_else(unreadable)?.to_owned(),
        secret_key: SecretValue::new(field("SecretAccessKey").ok_or_else(unreadable)?),
        session_token: field("SessionToken").map(SecretValue::new),
        expires_at_ms,
    })
}

fn expiration_of(text: &str) -> Option<u64> {
    let seconds = text.get(..19)?;
    let rest = text.get(19..)?;
    let utc = match rest.strip_prefix('.') {
        Some(fraction) => {
            let zone = fraction.trim_start_matches(|digit: char| digit.is_ascii_digit());
            zone == "Z" || zone == "+00:00"
        }
        None => rest == "Z" || rest == "+00:00",
    };
    utc.then(|| expiration_ms(&format!("{seconds}Z"))).flatten()
}

fn filed(text: &str, profile: &str) -> Option<AwsKeys> {
    let mut inside = false;
    let (mut access, mut secret, mut token) = (None, None, None);
    for line in text.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            inside = header.split_once(']').map(|(name, _)| name.trim()) == Some(profile);
            continue;
        }
        if !inside || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().to_owned();
        match name.trim() {
            "aws_access_key_id" => access = Some(value),
            "aws_secret_access_key" => secret = Some(value),
            "aws_session_token" => token = Some(value),
            _ => {}
        }
    }
    Some(AwsKeys {
        access_key: access.filter(|value| !value.is_empty())?,
        secret_key: SecretValue::new(secret.filter(|value| !value.is_empty())?),
        session_token: token
            .filter(|value| !value.is_empty())
            .map(SecretValue::new),
        expires_at_ms: None,
    })
}

pub struct ProfileKeys {
    profile: String,
    export: Arc<dyn KeyExport>,
    credentials_file: PathBuf,
    held: Mutex<Option<AwsKeys>>,
}

impl ProfileKeys {
    pub fn new(
        profile: &str,
        export: Arc<dyn KeyExport>,
        credentials_file: PathBuf,
    ) -> Result<Self, CredentialsError> {
        if !is_profile_name(profile) || profile.starts_with('-') {
            return Err(CredentialsError::Unavailable(format!(
                "{profile:?} is not a profile name"
            )));
        }
        Ok(Self {
            profile: profile.to_owned(),
            export,
            credentials_file,
            held: Mutex::new(None),
        })
    }

    async fn fresh(&self) -> Result<AwsKeys, CredentialsError> {
        match self.export.export(&self.profile).await {
            Ok(Some(text)) => exported(&text),
            Ok(None) => {
                let text = tokio::fs::read_to_string(&self.credentials_file)
                    .await
                    .unwrap_or_default();
                filed(&text, &self.profile).ok_or_else(|| {
                    CredentialsError::Unavailable(format!(
                        "the profile {} needs the AWS CLI: it keeps no access key in the credentials file",
                        self.profile
                    ))
                })
            }
            Err(reason) => Err(CredentialsError::Unavailable(reason)),
        }
    }
}

#[async_trait]
impl AwsCredentials for ProfileKeys {
    async fn keys(&self) -> Result<AwsKeys, CredentialsError> {
        let mut held = self.held.lock().await;
        let good = held.as_ref().is_some_and(|keys| {
            keys.expires_at_ms
                .is_none_or(|at| at > wall_ms().saturating_add(RENEW_BEFORE_MS))
        });
        if !good {
            *held = Some(self.fresh().await?);
        }
        held.clone().ok_or_else(|| {
            CredentialsError::Unavailable("the profile gave no credentials".to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expiration_reads_with_or_without_fractions() {
        let whole = expiration_of("2026-12-06T12:00:00Z");
        assert!(whole.is_some());
        assert_eq!(expiration_of("2026-12-06T12:00:00+00:00"), whole);
        assert_eq!(expiration_of("2026-12-06T12:00:00.123456+00:00"), whole);
        assert_eq!(expiration_of("2026-12-06T12:00:00.5Z"), whole);
        assert_eq!(expiration_of("2026-12-06T12:00:00+02:00"), None);
        assert_eq!(expiration_of("soon"), None);
    }
}
