use std::{sync::Arc, time::Duration};

use crate::{
    credentials::wall_ms,
    install_tls_backend,
    query::{error_kind, host_of, plain, CallError},
    sigv4::{self, Request, Signing},
    AwsCredentials,
};

const CONTENT_TYPE: &str = "application/x-amz-json-1.1";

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
    client: reqwest::Client,
    service: String,
    endpoint: String,
    host: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
}

impl JsonApi {
    pub fn new(
        service: &str,
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        install_tls_backend();
        plain(region, "an AWS region")?;
        let endpoint = endpoint.trim_end_matches('/').to_owned();
        let host = host_of(&endpoint)
            .ok_or_else(|| CallError::NotSent(format!("{endpoint:?} is not an AWS endpoint")))?
            .to_owned();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(10)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| CallError::NotSent(format!("http client: {error}")))?;
        Ok(Self {
            client,
            service: service.to_owned(),
            endpoint,
            host,
            region: region.to_owned(),
            credentials,
        })
    }

    pub async fn call(
        &self,
        target: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, CallError> {
        let body = body.to_string();
        let keys = self
            .credentials
            .keys()
            .await
            .map_err(|error| CallError::NotSent(error.0))?;
        let amz_date = sigv4::amz_date(i64::try_from(wall_ms() / 1000).unwrap_or(i64::MAX))
            .ok_or_else(|| CallError::NotSent("the clock reads no date".to_owned()))?;
        let mut headers = vec![
            ("content-type", CONTENT_TYPE),
            ("host", self.host.as_str()),
            ("x-amz-date", amz_date.as_str()),
            ("x-amz-target", target),
        ];
        if let Some(token) = &keys.session_token {
            headers.push(("x-amz-security-token", token.expose()));
        }
        let authorization = sigv4::authorization(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: &self.service,
                amz_date: &amz_date,
            },
            &Request {
                method: "POST",
                path: "/",
                query: "",
                headers: &headers,
                payload: body.as_bytes(),
            },
        );
        let mut request = self
            .client
            .post(format!("{}/", self.endpoint))
            .header("authorization", authorization)
            .body(body);
        for (name, value) in headers {
            if name != "host" {
                request = request.header(name, value);
            }
        }
        let answer = request.send().await.map_err(|error| {
            tracing::debug!(
                service = self.service,
                call = target,
                "aws call failed: {}",
                error_kind(&error)
            );
            if error.is_connect() || error.is_builder() {
                CallError::NotSent(error_kind(&error))
            } else {
                CallError::Lost(error_kind(&error))
            }
        })?;
        let status = answer.status();
        let text = answer
            .text()
            .await
            .map_err(|error| CallError::Lost(error_kind(&error)))?;
        if !status.is_success() {
            let error = api_error(status.as_u16(), &text);
            tracing::debug!(
                service = self.service,
                call = target,
                status = status.as_u16(),
                code = error.code(),
                "aws call"
            );
            return Err(error);
        }
        tracing::debug!(
            service = self.service,
            call = target,
            status = status.as_u16(),
            "aws call"
        );
        serde_json::from_str(&text)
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
