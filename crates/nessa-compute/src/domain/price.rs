use super::ComputeCloud;

const MOST_PRICES: usize = 300;
const LONGEST_NAME: usize = 128;
const MOST_MICROS: u64 = 10_000_000_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Price {
    pub cloud: ComputeCloud,
    pub shape: String,
    pub gpu: Option<String>,
    pub gpus: u16,
    pub cpus: Option<u16>,
    pub memory_gib: Option<u32>,
    pub micros_per_hour: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceList {
    checked_on: String,
    prices: Vec<Price>,
}

fn is_day(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST_NAME && !text.chars().any(char::is_control)
}

impl PriceList {
    pub fn new(checked_on: String, prices: Vec<Price>) -> Option<Self> {
        let plain = |price: &Price| {
            is_name(&price.shape)
                && price.gpu.as_deref().is_none_or(is_name)
                && (1..=MOST_MICROS).contains(&price.micros_per_hour)
        };
        (is_day(&checked_on) && prices.len() <= MOST_PRICES && prices.iter().all(plain))
            .then_some(Self { checked_on, prices })
    }

    pub fn checked_on(&self) -> &str {
        &self.checked_on
    }

    pub fn prices(&self) -> &[Price] {
        &self.prices
    }
}
