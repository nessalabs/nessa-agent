use std::collections::BTreeMap;

use nessa_agent_launch::spec::EgressProvider;
use serde::Deserialize;

use crate::domain::price::{LongContext, ModelPrice, PriceRow};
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
    max_input_tokens: u64,
    #[serde(default)]
    long_context: Option<LongRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LongRow {
    above_input_tokens: u64,
    input: u64,
    cache_read: u64,
    cache_write: BTreeMap<String, u64>,
    output: u64,
}

fn lifetimes(
    model: &str,
    rates: BTreeMap<String, u64>,
) -> Result<BTreeMap<CacheTtl, u64>, PriceError> {
    let mut cache_write = BTreeMap::new();
    for (lifetime, rate) in rates {
        let ttl = CacheTtl::parse(&lifetime).ok_or_else(|| PriceError::UnknownLifetime {
            model: model.to_owned(),
            lifetime: lifetime.clone(),
        })?;
        cache_write.insert(ttl, rate);
    }
    Ok(cache_write)
}

pub fn load(json: &str) -> Result<PriceTable, PriceError> {
    let book: Book =
        serde_json::from_str(json).map_err(|error| PriceError::Unreadable(error.to_string()))?;
    let mut rows = Vec::with_capacity(book.models.len());
    for row in book.models {
        let cache_write = lifetimes(&row.model, row.cache_write)?;
        let long_context = match row.long_context {
            None => None,
            Some(long) => {
                let long_writes = lifetimes(&row.model, long.cache_write)?;
                if long_writes.keys().ne(cache_write.keys())
                    || long.above_input_tokens >= row.max_input_tokens
                {
                    return Err(PriceError::LongContext { model: row.model });
                }
                Some(LongContext {
                    above_input_tokens: long.above_input_tokens,
                    input: long.input,
                    cache_read: long.cache_read,
                    cache_write: long_writes,
                    output: long.output,
                })
            }
        };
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
                max_input_tokens: row.max_input_tokens,
                long_context,
            },
        });
    }
    PriceTable::new(book.version, rows)
}
