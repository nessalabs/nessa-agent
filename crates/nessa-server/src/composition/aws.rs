use std::{sync::Arc, time::Duration};

use nessa_aws::{
    AwsCredentials, AwsKeys, InstanceRoleKeys, SecretValue, StaticKeys, METADATA_SERVICE,
};

const METADATA_TIMEOUT: Duration = Duration::from_secs(5);

fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(super) struct NoKeys {
    pub what: &'static str,
    pub why: String,
}

pub(super) fn credentials() -> Result<Arc<dyn AwsCredentials>, NoKeys> {
    match (
        variable("AWS_ACCESS_KEY_ID"),
        variable("AWS_SECRET_ACCESS_KEY"),
    ) {
        (Some(access_key), Some(secret)) => Ok(Arc::new(StaticKeys(AwsKeys {
            access_key,
            secret_key: SecretValue::new(secret),
            session_token: variable("AWS_SESSION_TOKEN").map(SecretValue::new),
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
