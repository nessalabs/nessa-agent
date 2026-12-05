use std::collections::BTreeMap;

use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::domain::price::ModelPrice;
use nessa_model_egress::domain::{
    normalize, CacheRequest, CacheTtl, InputBucket, PriceTable, TokenUsage, Usage,
};
use nessa_model_egress::infrastructure::{anthropic, openai};
use serde_json::Value;

const VECTORS: &str = include_str!("../../../protocol/egress/usage-vectors.json");

fn provider(vector: &Value) -> EgressProvider {
    serde_json::from_value(vector["provider"].clone()).unwrap()
}

fn price(vector: &Value) -> ModelPrice {
    let price = &vector["price"];
    let rate = |field: &str| price[field].as_u64().unwrap();
    ModelPrice {
        input: rate("input"),
        cache_read: rate("cacheRead"),
        cache_write: price["cacheWrite"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(ttl, rate)| (CacheTtl::parse(ttl).unwrap(), rate.as_u64().unwrap()))
            .collect::<BTreeMap<_, _>>(),
        output: rate("output"),
        server_tool_use: rate("serverToolUse"),
        max_output_tokens: 0,
        max_server_tool_uses: 0,
        max_input_tokens: 1_000_000,
        long_context: None,
    }
}

fn expected(vector: &Value) -> Usage {
    let usage = &vector["usage"];
    if usage == "missing" {
        return Usage::Missing;
    }
    let count = |field: &str| usage[field].as_u64().unwrap();
    Usage::Known(TokenUsage {
        uncached_input: count("uncachedInput"),
        cache_read: count("cacheRead"),
        cache_write: [
            count("cacheWrite5m"),
            count("cacheWrite30m"),
            count("cacheWrite1h"),
            count("cacheWrite12h"),
        ],
        unsplit_input: count("unsplitInput"),
        unsplit_ceiling: usage.get("unsplitCeiling").map(|ceiling| {
            match ceiling.as_str().unwrap() {
                "uncached" => InputBucket::Uncached,
                "cacheWrite5m" => InputBucket::CacheWrite(CacheTtl::M5),
                "cacheWrite30m" => InputBucket::CacheWrite(CacheTtl::M30),
                "cacheWrite1h" => InputBucket::CacheWrite(CacheTtl::H1),
                "cacheWrite12h" => InputBucket::CacheWrite(CacheTtl::H12),
                other => panic!("unknown ceiling {other}"),
            }
        }),
        output: count("output"),
        reasoning: count("reasoning"),
        server_tool_uses: count("serverToolUses"),
    })
}

#[test]
fn every_usage_vector_normalizes_and_prices_as_written() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let vectors = vectors["vectors"].as_array().unwrap();
    assert!(vectors.len() >= 11);
    for vector in vectors {
        let name = vector["name"].as_str().unwrap();
        let provider = provider(vector);
        let table = PriceTable::single("vectors", provider, "model", price(vector));
        let usage = expected(vector);
        if let Some(raw) = vector.get("rawUsage") {
            let report = match provider {
                EgressProvider::Anthropic => anthropic::report(raw),
                EgressProvider::Openai => openai::report(raw),
            };
            let request = CacheRequest {
                ttls: vector["requestTtls"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|ttl| CacheTtl::parse(ttl.as_str().unwrap()).unwrap())
                    .collect(),
            };
            assert_eq!(
                normalize(provider, &report, &request),
                usage,
                "{name}: normalize"
            );
        }
        let cost = match usage {
            Usage::Known(usage) => table.cost(provider, "model", &usage).map(|cost| cost.get()),
            Usage::Missing => None,
        };
        assert_eq!(cost, vector["costMicros"].as_i64(), "{name}: cost");
    }
}

#[test]
fn the_shipped_price_book_loads_and_every_row_offers_rates_for_its_lifetimes() {
    let book = include_str!("../../../protocol/defaults/model-prices.json");
    let table = nessa_model_egress::infrastructure::price_book::load(book).unwrap();
    assert!(!table.version.is_empty());
}

#[test]
fn a_price_book_with_an_unknown_lifetime_is_refused() {
    let book = r#"{"version":"v","models":[{"provider":"openai","model":"m","input":1,"cacheRead":1,
        "cacheWrite":{"2h":1},"output":1,"serverToolUse":0,"maxOutputTokens":1,"maxServerToolUses":0,"maxInputTokens":1}]}"#;
    assert!(nessa_model_egress::infrastructure::price_book::load(book).is_err());
}
