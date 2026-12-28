use std::{sync::Arc, time::Duration};

use crate::{
    sigv4,
    transport::{SendError, SignedCalls},
    xml::{self, Element},
    AwsCredentials,
};

const CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=utf-8";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    SignedOut(String),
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
            Self::SignedOut(_) | Self::NotSent(_) | Self::Lost(_) => "",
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

pub(crate) fn api_error(status: u16, body: &str) -> CallError {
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

impl From<SendError> for CallError {
    fn from(error: SendError) -> Self {
        match error {
            SendError::SignedOut(reason) => Self::SignedOut(reason),
            SendError::Credentials(reason) | SendError::NotConnected(reason) => {
                Self::NotSent(reason)
            }
            SendError::Clock => Self::NotSent("the clock reads no date".to_owned()),
            SendError::Lost(reason) => Self::Lost(reason),
        }
    }
}

pub struct QueryApi {
    post: SignedCalls,
    version: String,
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
        plain(region, "an AWS region")?;
        let post = SignedCalls::new(
            service,
            endpoint,
            region,
            credentials,
            Duration::from_secs(10),
            call_timeout,
        )
        .map_err(CallError::NotSent)?;
        Ok(Self {
            post,
            version: version.to_owned(),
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
        let answer = self
            .post
            .post(action, CONTENT_TYPE, None, body.as_bytes())
            .await?;
        let text = String::from_utf8_lossy(&answer.body);
        if !answer.is_success() {
            return Err(api_error(answer.status, &text));
        }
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
