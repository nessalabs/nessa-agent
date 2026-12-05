use nessa_agent_launch::spec::EgressProvider;
use serde_json::Value;

use crate::domain::price::{ModelPrice, PriceTable};
use crate::domain::{CacheRequest, CacheTtl};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestShape {
    pub model: String,
    pub cache: CacheRequest,
    pub counted_input: u64,
    pub max_output: u64,
    pub max_server_tools: u64,
    pub stream: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShapeError {
    NotJson,
    NoModel,
    Unpriced { model: String },
    UnknownLifetime { model: String, lifetime: String },
}

const ANTHROPIC_DEFAULT_TTL: CacheTtl = CacheTtl::M5;
const OPENAI_DEFAULT_TTL: CacheTtl = CacheTtl::M30;

pub fn read_request(
    provider: EgressProvider,
    body: &[u8],
    prices: &PriceTable,
) -> Result<RequestShape, ShapeError> {
    let json: Value = serde_json::from_slice(body).map_err(|_| ShapeError::NotJson)?;
    let model = json
        .get("model")
        .and_then(Value::as_str)
        .filter(|model| !model.is_empty())
        .ok_or(ShapeError::NoModel)?
        .to_owned();
    let Some(price) = prices.model(provider, &model) else {
        return Err(ShapeError::Unpriced { model });
    };
    let (ttls, output_field) = match provider {
        EgressProvider::Anthropic => (
            lifetimes(&json, "cache_control", ANTHROPIC_DEFAULT_TTL, &model)?,
            "max_tokens",
        ),
        EgressProvider::Openai => {
            let mut ttls = lifetimes(&json, "prompt_cache_breakpoint", OPENAI_DEFAULT_TTL, &model)?;
            if !price.cache_write.is_empty() {
                let chosen = match json.pointer("/prompt_cache_options/ttl") {
                    None | Some(Value::Null) => OPENAI_DEFAULT_TTL,
                    Some(value) => lifetime(value, &model)?,
                };
                ttls.push(chosen);
            }
            (ttls, "max_output_tokens")
        }
    };
    let mut ttls = ttls;
    ttls.sort();
    ttls.dedup();
    if let Some(missing) = ttls.iter().find(|ttl| !price.cache_write.contains_key(ttl)) {
        return Err(ShapeError::UnknownLifetime {
            model,
            lifetime: missing.as_str().to_owned(),
        });
    }
    let max_output = json
        .get(output_field)
        .and_then(Value::as_u64)
        .unwrap_or(price.max_output_tokens);
    Ok(RequestShape {
        max_server_tools: server_tools(provider, &json, price),
        stream: json.get("stream").and_then(Value::as_bool).unwrap_or(false),
        counted_input: body.len() as u64,
        max_output,
        cache: CacheRequest { ttls },
        model,
    })
}

fn lifetime(value: &Value, model: &str) -> Result<CacheTtl, ShapeError> {
    let text = value.as_str().unwrap_or_default();
    CacheTtl::parse(text).ok_or_else(|| ShapeError::UnknownLifetime {
        model: model.to_owned(),
        lifetime: value.to_string(),
    })
}

fn lifetimes(
    json: &Value,
    key: &str,
    default: CacheTtl,
    model: &str,
) -> Result<Vec<CacheTtl>, ShapeError> {
    let mut found = Vec::new();
    let mut pending = vec![json];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(map) => {
                for (name, inner) in map {
                    if name == key {
                        match inner {
                            Value::Null => {}
                            Value::Object(marker) => found.push(match marker.get("ttl") {
                                None | Some(Value::Null) => default,
                                Some(ttl) => lifetime(ttl, model)?,
                            }),
                            _ => found.push(default),
                        }
                    } else {
                        pending.push(inner);
                    }
                }
            }
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    Ok(found)
}

fn server_tools(provider: EgressProvider, json: &Value, price: &ModelPrice) -> u64 {
    if provider != EgressProvider::Anthropic {
        return 0;
    }
    json.get("tools")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|tool| {
            tool.get("type")
                .and_then(Value::as_str)
                .is_some_and(|kind| kind.starts_with("web_search"))
        })
        .map(|tool| {
            tool.get("max_uses")
                .and_then(Value::as_u64)
                .unwrap_or(price.max_server_tool_uses)
        })
        .fold(0u64, u64::saturating_add)
}
