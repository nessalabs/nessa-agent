use nessa_telemetry::ServiceAnswer;
use std::time::Duration;

pub(crate) const SERVICE_ANSWERS_WITHIN: Duration = Duration::from_secs(15);

pub(crate) fn service_client(
    user_agent: &str,
    within: Duration,
) -> reqwest::Result<reqwest::Client> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(user_agent)
        .timeout(within)
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnreadBody {
    Lost,
    TooLarge,
}

pub(crate) async fn bounded_body(
    mut response: ServiceAnswer,
    most: usize,
) -> Result<Vec<u8>, UnreadBody> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| UnreadBody::Lost)? {
        if chunk.len() > most - bytes.len() {
            return Err(UnreadBody::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
