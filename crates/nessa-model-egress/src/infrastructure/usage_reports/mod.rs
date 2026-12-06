mod accounts_file;
mod anthropic;
mod fake;
mod openai;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use serde::de::DeserializeOwned;

pub use accounts_file::{FileReportAccounts, ReportFile, ReportSchedule};
pub use anthropic::AnthropicCostReport;
pub use fake::FakeUsageReport;
pub use openai::OpenaiCostReport;

use crate::application::{ProviderDay, ProviderUsageReport, ReportAccess, ReportError};
use crate::domain::UtcDay;

const REPORT_WITHIN: Duration = Duration::from_secs(30);
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;
const MAX_PAGES: usize = 32;

pub struct ProviderReports {
    pub anthropic: Arc<dyn ProviderUsageReport>,
    pub openai: Arc<dyn ProviderUsageReport>,
}

#[async_trait]
impl ProviderUsageReport for ProviderReports {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError> {
        match access.provider {
            EgressProvider::Anthropic => self.anthropic.day(access, day).await,
            EgressProvider::Openai => self.openai.day(access, day).await,
        }
    }
}

fn address(url: &str, query: &[(&str, String)]) -> Result<reqwest::Url, ReportError> {
    let mut address = reqwest::Url::parse(url)
        .map_err(|_| ReportError::Unavailable("the report address is not a URL".into()))?;
    address
        .query_pairs_mut()
        .extend_pairs(query.iter().map(|(name, value)| (*name, value.as_str())));
    Ok(address)
}

async fn page<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T, ReportError> {
    let unavailable =
        |error: reqwest::Error| ReportError::Unavailable(error.without_url().to_string());
    let mut response = request
        .timeout(REPORT_WITHIN)
        .send()
        .await
        .map_err(unavailable)?;
    let status = response.status().as_u16();
    if status >= 500 || status == 429 {
        return Err(ReportError::Unavailable(format!("status {status}")));
    }
    if status != 200 {
        return Err(ReportError::Refused(status));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
        if body.len() + chunk.len() > MAX_REPORT_BYTES {
            return Err(ReportError::Malformed("a page over the size limit".into()));
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body)
        .map_err(|_| ReportError::Malformed("a page that is not the documented shape".into()))
}
