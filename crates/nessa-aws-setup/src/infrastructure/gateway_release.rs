use super::cloudformation::CloudFormationStacks;
use crate::application::{Release, Releases, StackError};
use async_trait::async_trait;
use std::sync::Arc;
use std::time::Duration;

pub const RELEASE_HEADER: &str = "x-nessa-release";
const HEALTH: &str = "/health";
const GATEWAY_NAME: &str = "GatewayName";

#[async_trait]
pub trait GatewayOrigin: Send + Sync {
    async fn origin(&self) -> Result<Option<String>, StackError>;
}

#[async_trait]
impl GatewayOrigin for CloudFormationStacks {
    async fn origin(&self) -> Result<Option<String>, StackError> {
        Ok(self
            .outputs()
            .await?
            .get(GATEWAY_NAME)
            .filter(|name| !name.is_empty())
            .map(|name| format!("https://{name}")))
    }
}

pub struct GatewayRelease {
    origin: Arc<dyn GatewayOrigin>,
    client: reqwest::Client,
    poll: Duration,
    asks: u32,
}

impl GatewayRelease {
    pub fn new(
        origin: Arc<dyn GatewayOrigin>,
        call_timeout: Duration,
        poll: Duration,
        asks: u32,
    ) -> Result<Self, StackError> {
        nessa_aws::install_tls_backend();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(10)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| StackError::Unavailable(format!("http client: {error}")))?;
        Ok(Self {
            origin,
            client,
            poll,
            asks,
        })
    }

    async fn says(&self, origin: &str) -> Option<String> {
        let answer = self
            .client
            .get(format!("{origin}{HEALTH}"))
            .send()
            .await
            .ok()?;
        if answer.status() != reqwest::StatusCode::OK {
            return None;
        }
        answer
            .headers()
            .get(RELEASE_HEADER)?
            .to_str()
            .ok()
            .map(str::to_owned)
    }
}

#[async_trait]
impl Releases for GatewayRelease {
    async fn serves(&self, release: &Release) -> Result<bool, StackError> {
        for ask in 0..self.asks {
            if ask > 0 {
                nessa_timer::clock::sleep(self.poll).await;
            }
            let Some(origin) = self.origin.origin().await? else {
                continue;
            };
            if self.says(&origin).await.as_deref() == Some(release.version.as_str()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
