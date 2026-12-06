use async_trait::async_trait;
use serde::Deserialize;

use super::{address, page, MAX_PAGES};
use crate::application::{ProviderDay, ProviderUsageReport, ReportAccess, ReportError};
use crate::domain::{CostMicros, UtcDay};

const MICROS_PER_CENT_POWER: u32 = 4;

pub struct AnthropicCostReport {
    client: reqwest::Client,
    base: String,
}

impl AnthropicCostReport {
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
    starting_at: String,
    results: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    amount: String,
    currency: String,
    workspace_id: Option<String>,
}

fn instant(day: UtcDay) -> String {
    format!("{day}T00:00:00Z")
}

#[async_trait]
impl ProviderUsageReport for AnthropicCostReport {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError> {
        let url = format!(
            "{}/v1/organizations/cost_report",
            self.base.trim_end_matches('/')
        );
        let (from, to) = (instant(day), instant(day.next()));
        let mut cost = CostMicros::ZERO;
        let mut found = false;
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut query = vec![
                ("starting_at", from.clone()),
                ("ending_at", to.clone()),
                ("bucket_width", "1d".to_owned()),
                ("group_by[]", "workspace_id".to_owned()),
                ("limit", "1".to_owned()),
            ];
            if let Some(next) = next.take() {
                query.push(("page", next));
            }
            let answer: Page = page(
                self.client
                    .get(address(&url, &query)?)
                    .header("anthropic-version", "2023-06-01")
                    .header("x-api-key", access.key.expose()),
            )
            .await?;
            for bucket in answer.data {
                if bucket.starting_at != from {
                    return Err(ReportError::Malformed("a bucket of another day".into()));
                }
                found = true;
                for item in bucket.results {
                    if item.workspace_id.as_deref().unwrap_or("") != access.scope {
                        continue;
                    }
                    if item.currency != "USD" {
                        return Err(ReportError::Malformed("a currency other than USD".into()));
                    }
                    let amount = CostMicros::from_decimal(&item.amount, MICROS_PER_CENT_POWER)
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
