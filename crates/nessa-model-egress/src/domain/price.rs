use std::collections::{BTreeMap, HashMap};

use nessa_agent_launch::spec::EgressProvider;

use super::budget::CostMicros;
use super::ledger::{CacheTtl, InputBucket, TokenUsage};

const PICO_PER_MICRO: u128 = 1_000_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelPrice {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: BTreeMap<CacheTtl, u64>,
    pub output: u64,
    pub server_tool_use: u64,
    pub max_output_tokens: u64,
    pub max_server_tool_uses: u64,
    pub max_input_tokens: u64,
    pub long_context: Option<LongContext>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LongContext {
    pub above_input_tokens: u64,
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: BTreeMap<CacheTtl, u64>,
    pub output: u64,
}

struct Card<'a> {
    input: u64,
    cache_read: u64,
    cache_write: &'a BTreeMap<CacheTtl, u64>,
    output: u64,
}

impl Card<'_> {
    fn unsplit_rate(&self, ceiling: InputBucket) -> u64 {
        match ceiling {
            InputBucket::Uncached => self.input,
            InputBucket::CacheWrite(longest) => self
                .cache_write
                .iter()
                .filter(|(ttl, _)| **ttl <= longest)
                .map(|(_, rate)| *rate)
                .fold(self.input, u64::max),
        }
    }

    fn costliest_input(&self, ttls: &[CacheTtl]) -> Option<u64> {
        ttls.iter().try_fold(self.input, |most, ttl| {
            self.cache_write.get(ttl).map(|rate| most.max(*rate))
        })
    }
}

impl ModelPrice {
    pub fn offers(&self) -> Vec<CacheTtl> {
        self.cache_write.keys().copied().collect()
    }

    fn card(&self, input_tokens: u64) -> Card<'_> {
        match &self.long_context {
            Some(long) if input_tokens > long.above_input_tokens => Card {
                input: long.input,
                cache_read: long.cache_read,
                cache_write: &long.cache_write,
                output: long.output,
            },
            _ => Card {
                input: self.input,
                cache_read: self.cache_read,
                cache_write: &self.cache_write,
                output: self.output,
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceTable {
    pub version: String,
    models: HashMap<(EgressProvider, String), ModelPrice>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PriceError {
    Unreadable(String),
    UnknownLifetime { model: String, lifetime: String },
    Duplicate { model: String },
    LongContext { model: String },
    Empty,
}

impl std::fmt::Display for PriceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(error) => write!(formatter, "the price book is unreadable: {error}"),
            Self::UnknownLifetime { model, lifetime } => write!(
                formatter,
                "the price book gives {model} a cache lifetime {lifetime:?} outside 5m, 30m, 1h and 12h"
            ),
            Self::Duplicate { model } => write!(formatter, "the price book lists {model} twice"),
            Self::LongContext { model } => write!(
                formatter,
                "the price book's long-context card for {model} must offer the same cache lifetimes and start below maxInputTokens"
            ),
            Self::Empty => formatter.write_str("the price book has no version or no models"),
        }
    }
}

impl std::error::Error for PriceError {}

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
        let price = self.model(provider, model)?;
        if !usage.is_well_formed() {
            return None;
        }
        let card = price.card(usage.input()?);
        let mut pico = u128::from(usage.uncached_input) * u128::from(card.input)
            + u128::from(usage.cache_read) * u128::from(card.cache_read)
            + u128::from(usage.output) * u128::from(card.output)
            + u128::from(usage.server_tool_uses) * u128::from(price.server_tool_use);
        for ttl in CacheTtl::ALL {
            let written = usage.cache_write[ttl.index()];
            if written > 0 {
                pico += u128::from(written) * u128::from(card.cache_write.get(&ttl).copied()?);
            }
        }
        if let Some(ceiling) = usage.unsplit_ceiling {
            pico += u128::from(usage.unsplit_input) * u128::from(card.unsplit_rate(ceiling));
        }
        micros(pico)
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
        let price = self.model(provider, model)?;
        let card = price.card(counted_input);
        let pico = u128::from(counted_input) * u128::from(card.costliest_input(ttls)?)
            + u128::from(max_output) * u128::from(card.output)
            + u128::from(max_server_tools) * u128::from(price.server_tool_use);
        micros(pico)
    }
}

fn micros(pico: u128) -> Option<CostMicros> {
    let rounded = pico.div_ceil(PICO_PER_MICRO);
    CostMicros::new(i64::try_from(rounded).ok()?)
}

#[cfg(test)]
mod tests {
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
