use std::{sync::Arc, time::Duration};

use crate::{
    query::{plain, CallError},
    transport::SignedCalls,
    AwsCredentials,
};

pub const CONTENT_TYPE: &str = "application/x-amz-json-1.1";

fn api_error(status: u16, body: &str) -> CallError {
    let json: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let text = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| json.get(name).and_then(serde_json::Value::as_str))
            .unwrap_or_default()
    };
    let kind = text(&["__type", "code"]);
    CallError::Api {
        status,
        code: kind.rsplit('#').next().unwrap_or_default().to_owned(),
        message: text(&["message", "Message"]).chars().take(200).collect(),
    }
}

pub struct JsonApi {
    post: SignedCalls,
}

impl JsonApi {
    pub fn new(
        service: &str,
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        plain(region, "an AWS region")?;
        SignedCalls::new(
            service,
            endpoint,
            region,
            credentials,
            Duration::from_secs(10),
            call_timeout,
        )
        .map(|post| Self { post })
        .map_err(CallError::NotSent)
    }

    pub async fn call(
        &self,
        target: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, CallError> {
        let answer = self
            .post
            .post(
                target,
                CONTENT_TYPE,
                Some(target),
                body.to_string().as_bytes(),
            )
            .await?;
        if !answer.is_success() {
            return Err(api_error(
                answer.status,
                &String::from_utf8_lossy(&answer.body),
            ));
        }
        serde_json::from_slice(&answer.body)
            .map_err(|_| CallError::Lost(format!("the {target} answer is unreadable")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_answer_reads_its_kind_without_the_namespace() {
        assert_eq!(
            api_error(
                400,
                r#"{"__type":"com.amazonaws.ssm#ParameterNotFound","message":"none"}"#
            ),
            CallError::Api {
                status: 400,
                code: "ParameterNotFound".to_owned(),
                message: "none".to_owned()
            }
        );
        assert_eq!(api_error(502, "<html>bad gateway</html>").code(), "");
    }
}
