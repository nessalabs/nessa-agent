use super::cloudformation::{CloudFormationStacks, ISSUER_PARAMETER, ZONE_PARAMETER};
use crate::application::{GatewayOrigin, Release, Releases, Served, StackError};
use async_trait::async_trait;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

pub const RELEASE_HEADER: &str = "x-nessa-release";
const HEALTH: &str = "/health";
const GATEWAY_NAME: &str = "GatewayName";
const PUBLIC_ADDRESS: &str = "GatewayPublicAddress";

#[async_trait]
impl GatewayOrigin for CloudFormationStacks {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        let Some(stack) = self.stack().await? else {
            return Ok(None);
        };
        let output = |name: &str| stack.outputs.get(name).filter(|value| !value.is_empty());
        let given = |name: &str| stack.parameters.get(name).filter(|value| !value.is_empty());
        let recorded = given(ZONE_PARAMETER).is_some();
        let issuer = given(ISSUER_PARAMETER).cloned();
        Ok(output(GATEWAY_NAME).map(|name| Served {
            origin: format!("https://{name}"),
            address: output(PUBLIC_ADDRESS)
                .filter(|address| address.parse::<Ipv4Addr>().is_ok())
                .cloned(),
            recorded,
            issuer,
        }))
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
            let Some(served) = self.origin.served().await? else {
                continue;
            };
            if self.says(&served.origin).await.as_deref() == Some(release.version.as_str()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
