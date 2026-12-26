use crate::application::{HostImages, StackError};
use async_trait::async_trait;
use nessa_aws::json::JsonApi;
use nessa_aws::query::CallError;
use nessa_aws::AwsCredentials;
use std::sync::Arc;
use std::time::Duration;

pub const HOST_IMAGE_PARAMETER: &str =
    "/aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-x86_64";
const SERVICE: &str = "ssm";
const GET_PARAMETER: &str = "AmazonSSM.GetParameter";

fn is_image_id(text: &str) -> bool {
    text.strip_prefix("ami-").is_some_and(|rest| {
        (8..=17).contains(&rest.len())
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

pub struct SsmHostImages {
    api: JsonApi,
}

impl SsmHostImages {
    pub fn endpoint(region: &str) -> String {
        format!("https://{SERVICE}.{region}.amazonaws.com")
    }

    pub fn new(
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, StackError> {
        JsonApi::new(SERVICE, endpoint, region, credentials, call_timeout)
            .map(|api| Self { api })
            .map_err(|error| StackError::Unavailable(format!("{error:?}")))
    }
}

#[async_trait]
impl HostImages for SsmHostImages {
    async fn current(&self) -> Result<String, StackError> {
        let answer = self
            .api
            .call(
                GET_PARAMETER,
                &serde_json::json!({ "Name": HOST_IMAGE_PARAMETER }),
            )
            .await
            .map_err(|error| match error {
                CallError::Api { code, message, .. }
                    if code == "AccessDeniedException" || code == "UnrecognizedClientException" =>
                {
                    StackError::Denied(if message.is_empty() { code } else { message })
                }
                CallError::Api { code, message, .. } => {
                    StackError::Unavailable(format!("{code}: {message}"))
                }
                CallError::SignedOut(reason) => StackError::SignedOut(reason),
                CallError::NotSent(reason) | CallError::Lost(reason) => {
                    StackError::Unavailable(reason)
                }
            })?;
        answer
            .pointer("/Parameter/Value")
            .and_then(serde_json::Value::as_str)
            .filter(|value| is_image_id(value))
            .map(str::to_owned)
            .ok_or_else(|| {
                StackError::Unavailable("the region names no Amazon Linux image".to_owned())
            })
    }
}
