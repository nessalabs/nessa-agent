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
    UnmeteredTool { model: String, tool: String },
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
    let max_server_tools =
        server_tools(provider, &json, price).map_err(|tool| ShapeError::UnmeteredTool {
            model: model.clone(),
            tool,
        })?;
    Ok(RequestShape {
        max_server_tools,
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

enum ToolBilling {
    TokensOnly,
    PerUse,
}

const ANTHROPIC_CLIENT_TOOL_PREFIXES: [&str; 5] =
    ["custom", "bash_", "text_editor_", "computer_", "memory_"];
const OPENAI_CLIENT_TOOLS: [&str; 4] = ["function", "custom", "local_shell", "apply_patch"];

fn billing(provider: EgressProvider, kind: Option<&str>) -> Option<ToolBilling> {
    match (provider, kind) {
        (EgressProvider::Anthropic, None) => Some(ToolBilling::TokensOnly),
        (EgressProvider::Anthropic, Some(kind)) if kind.starts_with("web_search_") => {
            Some(ToolBilling::PerUse)
        }
        (EgressProvider::Anthropic, Some(kind))
            if kind.starts_with("web_fetch_")
                || ANTHROPIC_CLIENT_TOOL_PREFIXES
                    .iter()
                    .any(|prefix| kind.starts_with(prefix)) =>
        {
            Some(ToolBilling::TokensOnly)
        }
        (EgressProvider::Openai, Some(kind)) if OPENAI_CLIENT_TOOLS.contains(&kind) => {
            Some(ToolBilling::TokensOnly)
        }
        _ => None,
    }
}

fn server_tools(provider: EgressProvider, json: &Value, price: &ModelPrice) -> Result<u64, String> {
    let mut uses = 0u64;
    for tool in json
        .get("tools")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = tool.get("type").and_then(Value::as_str);
        match billing(provider, kind) {
            Some(ToolBilling::TokensOnly) => {}
            Some(ToolBilling::PerUse) => {
                let most = tool
                    .get("max_uses")
                    .and_then(Value::as_u64)
                    .unwrap_or(price.max_server_tool_uses);
                uses = uses.saturating_add(most);
            }
            None => return Err(kind.unwrap_or("untyped").to_owned()),
        }
    }
    Ok(uses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn table(provider: EgressProvider) -> PriceTable {
        PriceTable::single(
            "t",
            provider,
            "m",
            ModelPrice {
                input: 1,
                cache_read: 1,
                cache_write: BTreeMap::new(),
                output: 1,
                server_tool_use: 1,
                max_output_tokens: 10,
                max_server_tool_uses: 7,
            },
        )
    }

    fn shape(provider: EgressProvider, tools: &str) -> Result<RequestShape, ShapeError> {
        let body = format!(r#"{{"model":"m","tools":{tools}}}"#);
        read_request(provider, body.as_bytes(), &table(provider))
    }

    #[test]
    fn every_tool_is_metered_or_refused() {
        let anthropic = EgressProvider::Anthropic;
        let openai = EgressProvider::Openai;
        assert_eq!(shape(anthropic, r#"[{"name":"read"},{"type":"custom"},{"type":"bash_20250124"},{"type":"web_fetch_20250910"}]"#).unwrap().max_server_tools, 0);
        assert_eq!(
            shape(
                anthropic,
                r#"[{"type":"web_search_20260318","max_uses":3},{"type":"web_search_20250305"}]"#
            )
            .unwrap()
            .max_server_tools,
            10
        );
        assert!(
            matches!(shape(anthropic, r#"[{"type":"code_execution_20250825"}]"#), Err(ShapeError::UnmeteredTool { tool, .. }) if tool == "code_execution_20250825")
        );
        assert_eq!(
            shape(
                openai,
                r#"[{"type":"function"},{"type":"custom"},{"type":"local_shell"}]"#
            )
            .unwrap()
            .max_server_tools,
            0
        );
        for tool in [
            "web_search",
            "file_search",
            "code_interpreter",
            "image_generation",
            "mcp",
        ] {
            assert!(
                matches!(
                    shape(openai, &format!(r#"[{{"type":"{tool}"}}]"#)),
                    Err(ShapeError::UnmeteredTool { .. })
                ),
                "{tool}"
            );
        }
        assert!(
            matches!(shape(openai, r#"[{"name":"untyped"}]"#), Err(ShapeError::UnmeteredTool { tool, .. }) if tool == "untyped")
        );
    }
}
