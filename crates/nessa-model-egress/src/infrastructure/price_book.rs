use std::collections::BTreeMap;

use nessa_agent_launch::spec::EgressProvider;
use serde::Deserialize;

use crate::domain::price::{ModelPrice, PriceRow};
use crate::domain::{CacheTtl, PriceError, PriceTable};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    version: String,
    models: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    provider: EgressProvider,
    model: String,
    input: u64,
    cache_read: u64,
    cache_write: BTreeMap<String, u64>,
    output: u64,
    server_tool_use: u64,
    max_output_tokens: u64,
    max_server_tool_uses: u64,
}

pub fn load(json: &str) -> Result<PriceTable, PriceError> {
    let book: Book =
        serde_json::from_str(json).map_err(|error| PriceError::Unreadable(error.to_string()))?;
    let mut rows = Vec::with_capacity(book.models.len());
    for row in book.models {
        let mut cache_write = BTreeMap::new();
        for (lifetime, rate) in row.cache_write {
            let ttl = CacheTtl::parse(&lifetime).ok_or_else(|| PriceError::UnknownLifetime {
                model: row.model.clone(),
                lifetime: lifetime.clone(),
            })?;
            cache_write.insert(ttl, rate);
        }
        rows.push(PriceRow {
            provider: row.provider,
            model: row.model,
            price: ModelPrice {
                input: row.input,
                cache_read: row.cache_read,
                cache_write,
                output: row.output,
                server_tool_use: row.server_tool_use,
                max_output_tokens: row.max_output_tokens,
                max_server_tool_uses: row.max_server_tool_uses,
            },
        });
    }
    PriceTable::new(book.version, rows)
}
