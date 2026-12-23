use serde::Deserialize;

use super::ComputeCloud;

pub const MOST_PRICE_BYTES: usize = 64 * 1024;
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
    pub checked_on: String,
    pub prices: Vec<Price>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    cloud: String,
    shape: String,
    gpu: Option<String>,
    gpus: u16,
    cpus: Option<u16>,
    memory_gib: Option<u32>,
    micros_per_hour: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    checked_on: String,
    prices: Vec<Row>,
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
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MOST_PRICE_BYTES {
            return None;
        }
        let file: File = serde_json::from_slice(bytes).ok()?;
        let plain = |row: &Row| {
            is_name(&row.shape)
                && row.gpu.as_deref().is_none_or(is_name)
                && (1..=MOST_MICROS).contains(&row.micros_per_hour)
        };
        if !is_day(&file.checked_on)
            || file.prices.len() > MOST_PRICES
            || !file.prices.iter().all(plain)
        {
            return None;
        }
        let prices = file.prices.into_iter().filter_map(|row| {
            Some(Price {
                cloud: ComputeCloud::parse(&row.cloud)?,
                shape: row.shape,
                gpu: row.gpu,
                gpus: row.gpus,
                cpus: row.cpus,
                memory_gib: row.memory_gib,
                micros_per_hour: row.micros_per_hour,
            })
        });
        Some(Self {
            checked_on: file.checked_on,
            prices: prices.collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(day: &str, row: &str) -> Option<PriceList> {
        PriceList::parse(format!(r#"{{"checkedOn":"{day}","new":1,"prices":[{row}]}}"#).as_bytes())
    }

    #[test]
    fn spec_compute_025_a_list_is_taken_whole_or_not_at_all() {
        let row = r#"{"cloud":"boat","shape":"small","gpus":0,"microsPerHour":18000}"#;
        let read = list("2026-12-23", row).unwrap();
        assert_eq!(read.checked_on, "2026-12-23");
        assert_eq!(read.prices[0].micros_per_hour, 18_000);
        let later = row.replace("boat", "a-later-cloud");
        assert!(list("2026-12-23", &later).unwrap().prices.is_empty());
        for bad in ["18000", "small"] {
            let to = if bad == "small" { "" } else { "0" };
            assert_eq!(list("2026-12-23", &row.replace(bad, to)), None);
        }
        assert_eq!(list("yesterday", row), None);
        assert_eq!(list("2026-12-23", &vec![row; 301].join(",")), None);
        assert_eq!(PriceList::parse(b"<html>"), None);
        assert_eq!(PriceList::parse(&vec![b' '; MOST_PRICE_BYTES + 1]), None);
    }
}
