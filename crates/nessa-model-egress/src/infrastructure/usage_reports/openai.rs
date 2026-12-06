use async_trait::async_trait;
use serde::Deserialize;

use super::{address, page, MAX_PAGES};
use crate::application::{ProviderDay, ProviderUsageReport, ReportAccess, ReportError};
use crate::domain::{CostMicros, UtcDay};

const MICROS_PER_DOLLAR_POWER: u32 = 6;

pub struct OpenaiCostReport {
    client: reqwest::Client,
    base: String,
}

impl OpenaiCostReport {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            client: crate::infrastructure::upstream::client(),
            base: base.into(),
        }
    }
}

#[derive(Deserialize)]
struct Page {
    data: Vec<Bucket>,
    has_more: bool,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct Bucket {
    start_time: u64,
    results: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    amount: Amount,
}

#[derive(Deserialize)]
struct Amount {
    value: serde_json::Number,
    currency: String,
}

#[async_trait]
impl ProviderUsageReport for OpenaiCostReport {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError> {
        let url = format!("{}/v1/organization/costs", self.base.trim_end_matches('/'));
        let (from, to) = (day.start_ms() / 1000, day.end_ms() / 1000);
        let mut cost = CostMicros::ZERO;
        let mut found = false;
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut query = vec![
                ("start_time", from.to_string()),
                ("end_time", to.to_string()),
                ("bucket_width", "1d".to_owned()),
                ("limit", "1".to_owned()),
            ];
            if !access.scope.is_empty() {
                query.push(("project_ids", access.scope.clone()));
            }
            if let Some(next) = next.take() {
                query.push(("page", next));
            }
            let answer: Page = page(
                self.client
                    .get(address(&url, &query)?)
                    .bearer_auth(access.key.expose()),
            )
            .await?;
            for bucket in answer.data {
                if bucket.start_time != from {
                    return Err(ReportError::Malformed("a bucket of another day".into()));
                }
                found = true;
                for item in bucket.results {
                    if !item.amount.currency.eq_ignore_ascii_case("usd") {
                        return Err(ReportError::Malformed("a currency other than USD".into()));
                    }
                    let text = item.amount.value.to_string();
                    if text.starts_with('-') {
                        continue;
                    }
                    let amount = CostMicros::from_decimal(&text, MICROS_PER_DOLLAR_POWER)
                        .ok_or_else(|| ReportError::Malformed("an amount".into()))?;
                    cost = cost
                        .checked_add(amount)
                        .ok_or_else(|| ReportError::Malformed("an amount".into()))?;
                }
            }
            match (answer.has_more, answer.next_page) {
                (false, _) => return Ok(found.then_some(ProviderDay { cost })),
                (true, Some(page)) => next = Some(page),
                (true, None) => {
                    return Err(ReportError::Malformed("more pages and no cursor".into()))
                }
            }
        }
        Err(ReportError::Malformed("too many pages".into()))
    }
}
