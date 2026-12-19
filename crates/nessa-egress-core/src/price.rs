use std::collections::BTreeMap;

use crate::budget::CostMicros;
use crate::usage::{CacheTtl, InputBucket, TokenUsage};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RateCard {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: [Option<u64>; 4],
    pub output: u64,
    pub server_tool_use: u64,
}

impl RateCard {
    fn from_map(
        input: u64,
        cache_read: u64,
        cache_write: &BTreeMap<CacheTtl, u64>,
        output: u64,
        server_tool_use: u64,
    ) -> Self {
        let mut writes = [None; 4];
        for ttl in CacheTtl::ALL {
            writes[ttl.index()] = cache_write.get(&ttl).copied();
        }
        Self {
            input,
            cache_read,
            cache_write: writes,
            output,
            server_tool_use,
        }
    }

    pub fn unsplit_rate(&self, ceiling: InputBucket) -> u64 {
        match ceiling {
            InputBucket::Uncached => self.input,
            InputBucket::CacheWrite(longest) => {
                let mut best = self.input;
                for ttl in CacheTtl::ALL {
                    if ttl <= longest {
                        if let Some(rate) = self.cache_write[ttl.index()] {
                            best = best.max(rate);
                        }
                    }
                }
                best
            }
        }
    }

    pub fn costliest_input(&self, ttls: &[CacheTtl]) -> Option<u64> {
        ttls.iter().try_fold(self.input, |most, ttl| {
            self.cache_write[ttl.index()].map(|rate| most.max(rate))
        })
    }

    pub fn cost_pico(&self, usage: &TokenUsage) -> Option<u128> {
        if !usage.is_well_formed() {
            return None;
        }
        usage.input()?;
        let mut pico = (u128::from(usage.uncached_input) * u128::from(self.input))
            .checked_add(u128::from(usage.cache_read) * u128::from(self.cache_read))?
            .checked_add(u128::from(usage.output) * u128::from(self.output))?
            .checked_add(u128::from(usage.server_tool_uses) * u128::from(self.server_tool_use))?;
        for ttl in CacheTtl::ALL {
            let written = usage.cache_write[ttl.index()];
            if written > 0 {
                let rate = self.cache_write[ttl.index()]?;
                pico = pico.checked_add(u128::from(written) * u128::from(rate))?;
            }
        }
        if let Some(ceiling) = usage.unsplit_ceiling {
            pico = pico.checked_add(
                u128::from(usage.unsplit_input) * u128::from(self.unsplit_rate(ceiling)),
            )?;
        }
        Some(pico)
    }

    pub fn cost(&self, usage: &TokenUsage) -> Option<CostMicros> {
        micros(self.cost_pico(usage)?)
    }

    pub fn reservation_pico(
        &self,
        ttls: &[CacheTtl],
        counted_input: u64,
        max_output: u64,
        max_server_tools: u64,
    ) -> Option<u128> {
        (u128::from(counted_input) * u128::from(self.costliest_input(ttls)?))
            .checked_add(u128::from(max_output) * u128::from(self.output))?
            .checked_add(u128::from(max_server_tools) * u128::from(self.server_tool_use))
    }

    pub fn reservation(
        &self,
        ttls: &[CacheTtl],
        counted_input: u64,
        max_output: u64,
        max_server_tools: u64,
    ) -> Option<CostMicros> {
        micros(self.reservation_pico(ttls, counted_input, max_output, max_server_tools)?)
    }
}

impl ModelPrice {
    pub fn offers(&self) -> Vec<CacheTtl> {
        self.cache_write.keys().copied().collect()
    }

    pub fn card(&self, input_tokens: u64) -> RateCard {
        match &self.long_context {
            Some(long) if input_tokens > long.above_input_tokens => RateCard::from_map(
                long.input,
                long.cache_read,
                &long.cache_write,
                long.output,
                self.server_tool_use,
            ),
            _ => RateCard::from_map(
                self.input,
                self.cache_read,
                &self.cache_write,
                self.output,
                self.server_tool_use,
            ),
        }
    }

    pub fn cost(&self, usage: &TokenUsage) -> Option<CostMicros> {
        if !usage.is_well_formed() {
            return None;
        }
        self.card(usage.input()?).cost(usage)
    }

    pub fn reservation(
        &self,
        ttls: &[CacheTtl],
        counted_input: u64,
        max_output: u64,
        max_server_tools: u64,
    ) -> Option<CostMicros> {
        self.card(counted_input)
            .reservation(ttls, counted_input, max_output, max_server_tools)
    }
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

pub(crate) fn micros(pico: u128) -> Option<CostMicros> {
    let rounded = pico.div_ceil(PICO_PER_MICRO);
    CostMicros::new(i64::try_from(rounded).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_and_reservation_return_none_instead_of_panicking_on_u128_overflow() {
        let card = RateCard {
            input: u64::MAX,
            cache_read: u64::MAX,
            cache_write: [Some(u64::MAX); 4],
            output: u64::MAX,
            server_tool_use: u64::MAX,
        };
        let usage = TokenUsage {
            uncached_input: u64::MAX,
            output: u64::MAX,
            ..TokenUsage::default()
        };
        assert_eq!(card.cost(&usage), None);
        assert_eq!(card.reservation(&[], u64::MAX, u64::MAX, u64::MAX), None);
    }
}
