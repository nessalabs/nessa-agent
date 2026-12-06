use std::{sync::Arc, time::Duration};

use crate::{
    credentials::wall_ms,
    install_tls_backend,
    sigv4::{self, Request, Signing},
    xml::{self, Element},
    AwsCredentials,
};

const CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=utf-8";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    NotSent(String),
    Lost(String),
    Api {
        status: u16,
        code: String,
        message: String,
    },
}

impl CallError {
    pub fn code(&self) -> &str {
        match self {
            Self::Api { code, .. } => code,
            Self::NotSent(_) | Self::Lost(_) => "",
        }
    }
}

pub fn plain(text: &str, what: &str) -> Result<(), CallError> {
    let ok = !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.$".contains(&byte));
    if ok {
        Ok(())
    } else {
        Err(CallError::NotSent(format!("{text:?} is not {what}")))
    }
}

pub(crate) fn host_of(endpoint: &str) -> Option<&str> {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))?;
    (!rest.is_empty() && !rest.contains(['/', '@', '?', '#'])).then_some(rest)
}

pub(crate) fn error_kind(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else if error.is_body() || error.is_decode() {
        "the answer was cut"
    } else if error.is_request() {
        "the request failed"
    } else {
        "the call failed"
    };
    kind.to_owned()
}

fn api_error(status: u16, body: &str) -> CallError {
    let error = xml::parse(body).and_then(|root| {
        let error = match root.child("Errors") {
            Some(errors) => errors.child("Error")?,
            None => root.child("Error")?,
        };
        Some((
            error.text_of("Code").to_owned(),
            error.text_of("Message").chars().take(200).collect(),
        ))
    });
    let (code, message) = error.unwrap_or_default();
    CallError::Api {
        status,
        code,
        message,
    }
}

pub fn unreadable(action: &str) -> CallError {
    CallError::Lost(format!("the {action} answer is unreadable"))
}

pub struct QueryApi {
    client: reqwest::Client,
    service: String,
    version: String,
    endpoint: String,
    host: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
}

impl QueryApi {
    pub fn new(
        service: &str,
        version: &str,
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
            version: version.to_owned(),
            endpoint,
            host,
            region: region.to_owned(),
            credentials,
        })
    }

    pub async fn call(
        &self,
        action: &str,
        mut pairs: Vec<(String, String)>,
    ) -> Result<Element, CallError> {
        pairs.push(("Action".to_owned(), action.to_owned()));
        pairs.push(("Version".to_owned(), self.version.clone()));
        let body = sigv4::form(&pairs);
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
                call = action,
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
                call = action,
                status = status.as_u16(),
                code = error.code(),
                "aws call"
            );
            return Err(error);
        }
        tracing::debug!(
            service = self.service,
            call = action,
            status = status.as_u16(),
            "aws call"
        );
        xml::parse(&text).ok_or_else(|| unreadable(action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_answer_reads_its_code() {
        let body = "<?xml version=\"1.0\"?><Response><Errors><Error>\
            <Code>IdempotentParameterMismatch</Code><Message>other parameters</Message>\
            </Error></Errors><RequestID>r</RequestID></Response>";
        assert_eq!(
            api_error(400, body),
            CallError::Api {
                status: 400,
                code: "IdempotentParameterMismatch".to_owned(),
                message: "other parameters".to_owned()
            }
        );
        assert_eq!(api_error(502, "<html>bad gateway</html>").code(), "");
    }

    #[test]
    fn an_endpoint_names_its_host() {
        assert_eq!(
            host_of("https://ec2.us-east-1.amazonaws.com"),
            Some("ec2.us-east-1.amazonaws.com")
        );
        assert_eq!(host_of("http://127.0.0.1:4010"), Some("127.0.0.1:4010"));
        assert_eq!(host_of("ec2.amazonaws.com"), None);
        assert_eq!(host_of("https://user@evil"), None);
    }

    #[test]
    fn an_error_response_reads_its_code() {
        let body = "<ErrorResponse xmlns=\"http://cloudformation.amazonaws.com/doc/2010-05-15/\">\
            <Error><Type>Sender</Type><Code>ValidationError</Code>\
            <Message>Stack with id Nessa does not exist</Message></Error>\
            <RequestId>r</RequestId></ErrorResponse>";
        assert_eq!(
            api_error(400, body),
            CallError::Api {
                status: 400,
                code: "ValidationError".to_owned(),
                message: "Stack with id Nessa does not exist".to_owned()
            }
        );
    }
}
