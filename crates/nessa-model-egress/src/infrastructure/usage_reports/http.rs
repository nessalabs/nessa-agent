use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::application::{ProviderDay, ReportError};
use crate::domain::CostMicros;

const REPORT_WITHIN: Duration = Duration::from_secs(30);
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_PAGES: usize = 32;

pub(super) fn address(url: &str, query: &[(&str, String)]) -> Result<reqwest::Url, ReportError> {
    let mut address = reqwest::Url::parse(url)
        .map_err(|_| ReportError::Unavailable("the report address is not a URL".into()))?;
    address
        .query_pairs_mut()
        .extend_pairs(query.iter().map(|(name, value)| (*name, value.as_str())));
    Ok(address)
}

pub(super) async fn page<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<T, ReportError> {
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

#[derive(Default)]
pub(super) struct Sum(i64);

impl Sum {
    pub(super) fn add(
        &mut self,
        amount: &str,
        micros_per_unit_power: u32,
    ) -> Result<(), ReportError> {
        let malformed = || ReportError::Malformed("an amount".into());
        let (credit, size) = amount
            .strip_prefix('-')
            .map_or((false, amount), |size| (true, size));
        let micros = CostMicros::from_decimal(size, micros_per_unit_power)
            .ok_or_else(malformed)?
            .get();
        self.0 = self
            .0
            .checked_add(if credit { -micros } else { micros })
            .ok_or_else(malformed)?;
        Ok(())
    }

    pub(super) fn day(&self) -> Result<ProviderDay, ReportError> {
        CostMicros::new(self.0.max(0))
            .map(|cost| ProviderDay { cost })
            .ok_or_else(|| ReportError::Malformed("an amount".into()))
    }
}
