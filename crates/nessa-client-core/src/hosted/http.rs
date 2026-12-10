//! Blocking HTTP to a hosted gateway and its identity provider, for every
//! client that signs in through [`super`]: the CLI and the phone.
use super::{Answer, HostedError, HostedHttp};
use std::io::Read;
use std::time::Duration;

/// Blocking HTTP that never follows a redirect. Certificates are checked
/// against the platform's trust store. Not for use inside an async runtime.
pub struct ReqwestHttp(reqwest::blocking::Client);

impl ReqwestHttp {
    /// A client with a 15 second limit on each exchange.
    ///
    /// # Errors
    /// [`HostedError::Unreachable`] when the client cannot be built.
    pub fn new() -> Result<Self, HostedError> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Nessa")
            .build()
            .map(Self)
            .map_err(|_| HostedError::Unreachable)
    }
}

/// The most an answer's body may hold.
pub const BODY_LIMIT: u64 = 1 << 20;

impl ReqwestHttp {
    pub(crate) fn client(&self) -> &reqwest::blocking::Client {
        &self.0
    }
}

/// An answer's status and body, refused once the body passes `BODY_LIMIT`:
/// read no further than one byte past it, never cut short and parsed.
pub(crate) fn bounded_body(response: reqwest::blocking::Response) -> Option<(u16, Vec<u8>)> {
    let status = response.status().as_u16();
    let mut body = Vec::new();
    response.take(BODY_LIMIT + 1).read_to_end(&mut body).ok()?;
    (body.len() as u64 <= BODY_LIMIT).then_some((status, body))
}

fn answer(response: reqwest::blocking::Response) -> Result<Answer, HostedError> {
    let (status, body) = bounded_body(response).ok_or(HostedError::Unreachable)?;
    Ok(Answer::from_bytes(status, &body))
}

impl HostedHttp for ReqwestHttp {
    fn get(&self, url: &str) -> Result<Answer, HostedError> {
        self.0
            .get(url)
            .header("accept", "application/json")
            .send()
            .map_err(|_| HostedError::Unreachable)
            .and_then(answer)
    }
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError> {
        self.0
            .post(url)
            .header("accept", "application/json")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(
                url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(form)
                    .finish(),
            )
            .send()
            .map_err(|_| HostedError::Unreachable)
            .and_then(answer)
    }
}
