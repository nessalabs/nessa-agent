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
}

impl ModelPrice {
    pub fn offers(&self) -> Vec<CacheTtl> {
        self.cache_write.keys().copied().collect()
    }

    fn rate(&self, bucket: InputBucket) -> Option<u64> {
        match bucket {
            InputBucket::Uncached => Some(self.input),
            InputBucket::CacheWrite(ttl) => self.cache_write.get(&ttl).copied(),
        }
    }

    fn costliest_input(&self, ttls: &[CacheTtl]) -> Option<u64> {
        ttls.iter().try_fold(self.input, |most, ttl| {
            self.cache_write.get(ttl).map(|rate| most.max(*rate))
        })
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
        let mut pico = u128::from(usage.uncached_input) * u128::from(price.input)
            + u128::from(usage.cache_read) * u128::from(price.cache_read)
            + u128::from(usage.output) * u128::from(price.output)
            + u128::from(usage.server_tool_uses) * u128::from(price.server_tool_use);
        for ttl in CacheTtl::ALL {
            let written = usage.cache_write[ttl.index()];
            if written > 0 {
                pico += u128::from(written) * u128::from(price.cache_write.get(&ttl).copied()?);
            }
        }
        if let Some(ceiling) = usage.unsplit_ceiling {
            let rate = price.rate(ceiling)?.max(price.input);
            pico += u128::from(usage.unsplit_input) * u128::from(rate);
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
        let pico = u128::from(counted_input) * u128::from(price.costliest_input(ttls)?)
            + u128::from(max_output) * u128::from(price.output)
            + u128::from(max_server_tools) * u128::from(price.server_tool_use);
        micros(pico)
    }
}

fn micros(pico: u128) -> Option<CostMicros> {
    let rounded = pico.div_ceil(PICO_PER_MICRO);
    CostMicros::new(i64::try_from(rounded).ok()?)
}
