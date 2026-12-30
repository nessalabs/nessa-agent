use std::time::Duration;

use crate::speech::application::{Chunk, Fetching, ModelSource};
use crate::speech::domain::NotFetched;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const SILENCE_TIMEOUT: Duration = Duration::from_secs(30);

pub struct HttpsSource;

fn client() -> Result<reqwest::Client, reqwest::Error> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(SILENCE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Nessa")
        .build()
}

fn unreachable(error: reqwest::Error) -> NotFetched {
    eprintln!("[nessa] the speech model was not fetched: {error}");
    NotFetched::Unreachable
}

impl ModelSource for HttpsSource {
    fn fetch<'a>(&'a self, address: &'a str, chunk: Chunk<'a>) -> Fetching<'a> {
        Box::pin(async move {
            let mut response = client()
                .map_err(unreachable)?
                .get(address)
                .send()
                .await
                .map_err(unreachable)?;
            if response.status() != reqwest::StatusCode::OK {
                eprintln!(
                    "[nessa] the speech model was not fetched: status {}",
                    response.status()
                );
                return Err(NotFetched::Unreachable);
            }
            while let Some(bytes) = response.chunk().await.map_err(unreachable)? {
                chunk(&bytes)?;
            }
            Ok(())
        })
    }
}
