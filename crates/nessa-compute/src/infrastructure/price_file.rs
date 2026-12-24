use serde::Deserialize;

use crate::domain::{ComputeCloud, Price, PriceList};

pub const MOST_PRICE_BYTES: usize = 64 * 1024;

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

pub fn read_prices(bytes: &[u8]) -> Option<PriceList> {
    if bytes.len() > MOST_PRICE_BYTES {
        return None;
    }
    let file: File = serde_json::from_slice(bytes).ok()?;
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
    PriceList::new(file.checked_on, prices.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(day: &str, row: &str) -> Option<PriceList> {
        read_prices(format!(r#"{{"checkedOn":"{day}","new":1,"prices":[{row}]}}"#).as_bytes())
    }

    #[test]
    fn spec_compute_025_a_list_is_taken_whole_or_not_at_all() {
        let row = r#"{"cloud":"boat","shape":"small","gpus":0,"microsPerHour":18000}"#;
        let read = list("2026-12-23", row).unwrap();
        assert_eq!(read.checked_on(), "2026-12-23");
        assert_eq!(read.prices()[0].micros_per_hour, 18_000);
        let later = row.replace("boat", "a-later-cloud");
        assert!(list("2026-12-23", &later).unwrap().prices().is_empty());
        for bad in ["18000", "small"] {
            let to = if bad == "small" { "" } else { "0" };
            assert_eq!(list("2026-12-23", &row.replace(bad, to)), None);
        }
        assert_eq!(list("yesterday", row), None);
        assert_eq!(list("2026-12-23", &vec![row; 301].join(",")), None);
        assert_eq!(read_prices(b"<html>"), None);
        assert_eq!(read_prices(&vec![b' '; MOST_PRICE_BYTES + 1]), None);
    }
}
