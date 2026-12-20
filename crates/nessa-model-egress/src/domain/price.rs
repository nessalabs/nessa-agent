use std::collections::HashMap;

use nessa_agent_launch::spec::EgressProvider;
pub use nessa_egress_core::price::{LongContext, ModelPrice, PriceError};

use super::budget::CostMicros;
use super::ledger::{CacheTtl, TokenUsage};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceTable {
    pub version: String,
    models: HashMap<(EgressProvider, String), ModelPrice>,
}

pub struct PriceRow {
    pub provider: EgressProvider,
    pub model: String,
    pub price: ModelPrice,
}

impl PriceTable {
    pub fn new(version: String, rows: Vec<PriceRow>) -> Result<Self, PriceError> {
        if version.trim().is_empty() || rows.is_empty() {
            return Err(PriceError::Empty);
        }
        let mut models = HashMap::new();
        for row in rows {
            if models
                .insert((row.provider, row.model.clone()), row.price)
                .is_some()
            {
                return Err(PriceError::Duplicate { model: row.model });
            }
        }
        Ok(Self { version, models })
    }

    pub fn single(version: &str, provider: EgressProvider, model: &str, price: ModelPrice) -> Self {
        Self {
            version: version.to_owned(),
            models: HashMap::from([((provider, model.to_owned()), price)]),
        }
    }

    pub fn model(&self, provider: EgressProvider, model: &str) -> Option<&ModelPrice> {
        self.models.get(&(provider, model.to_owned()))
    }

    pub fn cost(
        &self,
        provider: EgressProvider,
        model: &str,
        usage: &TokenUsage,
    ) -> Option<CostMicros> {
        self.model(provider, model)?.cost(usage)
    }

    pub fn reservation(
        &self,
        provider: EgressProvider,
        model: &str,
        ttls: &[CacheTtl],
        counted_input: u64,
        max_output: u64,
        max_server_tools: u64,
    ) -> Option<CostMicros> {
        self.model(provider, model)?
            .reservation(ttls, counted_input, max_output, max_server_tools)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::domain::ledger::{CacheRequest, Reported, Usage, UsageReport};
    use crate::domain::normalize;

    fn price(long_context: Option<LongContext>) -> PriceTable {
        PriceTable::single(
            "t",
            EgressProvider::Anthropic,
            "m",
            ModelPrice {
                input: 10,
                cache_read: 1,
                cache_write: BTreeMap::from([(CacheTtl::M5, 20), (CacheTtl::H1, 40)]),
                output: 100,
                server_tool_use: 0,
                max_output_tokens: 10,
                max_server_tool_uses: 0,
                max_input_tokens: 1_000,
                long_context,
            },
        )
    }

    fn known(report: &UsageReport, request: &CacheRequest) -> TokenUsage {
        match normalize(EgressProvider::Anthropic, report, request) {
            Usage::Known(usage) => usage,
            Usage::Missing => panic!("missing"),
        }
    }

    #[test]
    fn a_cache_write_the_request_did_not_announce_is_priced_at_the_costliest_write() {
        let report = UsageReport {
            input_total: Reported::Count(0),
            cache_read: Reported::Count(0),
            cache_write_total: Reported::Count(1_000_000),
            cache_write_by_ttl: None,
            output: Reported::Count(0),
            reasoning: Reported::Absent,
            server_tool_uses: Reported::Absent,
        };
        let usage = known(&report, &CacheRequest::default());
        let cost = price(None)
            .cost(EgressProvider::Anthropic, "m", &usage)
            .unwrap();
        assert_eq!(cost.get(), 40);
    }

    #[test]
    fn a_prompt_above_the_long_context_line_is_priced_on_the_long_card_whole() {
        let long = LongContext {
            above_input_tokens: 500,
            input: 30,
            cache_read: 3,
            cache_write: BTreeMap::from([(CacheTtl::M5, 60), (CacheTtl::H1, 120)]),
            output: 300,
        };
        let table = price(Some(long));
        let usage = |input| TokenUsage {
            uncached_input: input,
            output: 1_000,
            ..TokenUsage::default()
        };
        let cost = |input| {
            table
                .cost(EgressProvider::Anthropic, "m", &usage(input))
                .unwrap()
                .get()
        };
        assert_eq!(
            cost(500),
            (500 * 10 + 1_000 * 100_u64).div_ceil(1_000_000) as i64
        );
        assert_eq!(
            cost(100_000),
            (100_000 * 30 + 1_000 * 300_u64).div_ceil(1_000_000) as i64
        );
        let short = table
            .reservation(EgressProvider::Anthropic, "m", &[], 500, 10_000, 0)
            .unwrap();
        let long = table
            .reservation(EgressProvider::Anthropic, "m", &[], 501, 10_000, 0)
            .unwrap();
        assert!(long.get() > short.get());
    }
}
