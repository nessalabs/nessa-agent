use std::{sync::Arc, time::Duration};

use nessa_aws::{
    AwsCredentials, AwsKeys, InstanceRoleKeys, SecretValue, StaticKeys, METADATA_SERVICE,
};

const METADATA_TIMEOUT: Duration = Duration::from_secs(5);

fn read_trimmed(read: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    read(name)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(super) struct NoKeys {
    pub what: &'static str,
    pub why: String,
}

pub(super) fn credentials() -> Result<Arc<dyn AwsCredentials>, NoKeys> {
    credentials_from(|name| std::env::var(name).ok())
}

pub(super) fn credentials_from(
    read: impl Fn(&str) -> Option<String>,
) -> Result<Arc<dyn AwsCredentials>, NoKeys> {
    match (
        read_trimmed(&read, "AWS_ACCESS_KEY_ID"),
        read_trimmed(&read, "AWS_SECRET_ACCESS_KEY"),
    ) {
        (Some(access_key), Some(secret)) => Ok(Arc::new(StaticKeys(AwsKeys {
            access_key,
            secret_key: SecretValue::new(secret),
            session_token: read_trimmed(&read, "AWS_SESSION_TOKEN").map(SecretValue::new),
            expires_at_ms: None,
        }))),
        (None, None) => Ok(Arc::new(
            InstanceRoleKeys::new(METADATA_SERVICE, METADATA_TIMEOUT).map_err(|error| NoKeys {
                what: "instance role",
                why: error.to_string(),
            })?,
        )),
        _ => Err(NoKeys {
            what: "AWS keys",
            why: "AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY are set together or not at all"
                .to_owned(),
        }),
    }
}
