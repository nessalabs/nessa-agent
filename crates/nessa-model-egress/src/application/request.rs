use bytes::{BufMut, Bytes, BytesMut};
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
    pub service_tier: Option<&'static str>,
}

impl RequestShape {
    pub fn forwarded(&self, body: Bytes) -> Bytes {
        let Some(tier) = self.service_tier else {
            return body;
        };
        let Some(open) = body.iter().position(|byte| *byte == b'{') else {
            return body;
        };
        let field = format!("\"service_tier\":\"{tier}\",");
        let mut forwarded = BytesMut::with_capacity(body.len() + field.len());
        forwarded.put_slice(&body[..=open]);
        forwarded.put_slice(field.as_bytes());
        forwarded.put_slice(&body[open + 1..]);
        forwarded.freeze()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShapeError {
    NotJson,
    NoModel,
    Unpriced { model: String },
    UnknownLifetime { model: String, lifetime: String },
    UnmeteredTool { model: String, tool: String },
    UnmeteredField { model: String, field: String },
}

impl ShapeError {
    pub fn model(&self) -> &str {
        match self {
            Self::NotJson | Self::NoModel => "",
            Self::Unpriced { model }
            | Self::UnknownLifetime { model, .. }
            | Self::UnmeteredTool { model, .. }
            | Self::UnmeteredField { model, .. } => model,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NotJson | Self::NoModel => "nessa_request_unreadable",
            Self::Unpriced { .. } => "nessa_model_unpriced",
            Self::UnknownLifetime { .. } => "nessa_cache_lifetime_unpriced",
            Self::UnmeteredTool { .. } => "nessa_tool_unmetered",
            Self::UnmeteredField { .. } => "nessa_request_unmetered",
        }
    }
}

const ANTHROPIC_FIELDS: [&str; 16] = [
    "service_tier",
    "model",
    "messages",
    "system",
    "tools",
    "tool_choice",
    "max_tokens",
    "temperature",
    "top_p",
    "top_k",
    "stop_sequences",
    "metadata",
    "stream",
    "thinking",
    "output_config",
    "context_management",
];

const OPENAI_FIELDS: [&str; 23] = [
    "client_metadata",
    "model",
    "input",
    "instructions",
    "tools",
    "tool_choice",
    "parallel_tool_calls",
    "max_output_tokens",
    "max_tool_calls",
    "temperature",
    "top_p",
    "reasoning",
    "text",
    "include",
    "store",
    "stream",
    "stream_options",
    "metadata",
    "prompt_cache_key",
    "prompt_cache_options",
    "safety_identifier",
    "user",
    "service_tier",
];

const ANTHROPIC_STANDARD_TIER: &str = "standard_only";
const OPENAI_STANDARD_TIER: &str = "default";
const TOOLS_TOKEN_BOUND: u64 = 1_024;
const BUILT_IN_TOOL_TOKEN_BOUND: u64 = 1_024;
const ANTHROPIC_INLINE_SOURCES: [&str; 3] = ["base64", "text", "content"];
const IMAGE_TOKEN_BOUND: u64 = 16_384;

#[derive(Default)]
struct Inputs {
    images: u64,
    tools: u64,
    opaque: bool,
    tier: Option<&'static str>,
}

fn tier(json: &Value, standard: &'static str) -> Result<Option<&'static str>, String> {
    match json.get("service_tier") {
        None => Ok(Some(standard)),
        Some(Value::String(tier)) if tier == standard => Ok(None),
        Some(other) => Err(format!(
            "service_tier.{}",
            other.as_str().unwrap_or("untyped")
        )),
    }
}

fn tool_bound(json: &Value) -> u64 {
    let tools: Vec<&Value> = items(json.get("tools")).collect();
    if tools.is_empty() {
        return 0;
    }
    let built_in = tools
        .iter()
        .filter(|tool| !matches!(kind(tool), None | Some("custom" | "function")))
        .count() as u64;
    TOOLS_TOKEN_BOUND.saturating_add(built_in.saturating_mul(BUILT_IN_TOOL_TOKEN_BOUND))
}

const ANTHROPIC_DEFAULT_TTL: CacheTtl = CacheTtl::M5;
const OPENAI_DEFAULT_TTL: CacheTtl = CacheTtl::M30;

pub fn read_request(
    provider: EgressProvider,
    body: &[u8],
    prices: &PriceTable,
) -> Result<RequestShape, ShapeError> {
    if !single_keyed(body) {
        return Err(ShapeError::NotJson);
    }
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
    let unmetered = |field: String| ShapeError::UnmeteredField {
        model: model.clone(),
        field,
    };
    let inputs = match provider {
        EgressProvider::Anthropic => anthropic_inputs(&json),
        EgressProvider::Openai => openai_inputs(&json),
    }
    .map_err(unmetered)?;
    let (ttls, output_field) = match provider {
        EgressProvider::Anthropic => (
            lifetimes(
                &anthropic_markable(&json),
                "cache_control",
                ANTHROPIC_DEFAULT_TTL,
                &model,
            )?,
            "max_tokens",
        ),
        EgressProvider::Openai => {
            let mut ttls = lifetimes(
                &openai_markable(&json),
                "prompt_cache_breakpoint",
                OPENAI_DEFAULT_TTL,
                &model,
            )?;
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
        service_tier: inputs.tier,
        counted_input: if inputs.opaque {
            price.max_input_tokens
        } else {
            (body.len() as u64)
                .saturating_add(inputs.images.saturating_mul(IMAGE_TOKEN_BOUND))
                .saturating_add(inputs.tools)
                .min(price.max_input_tokens)
        },
        max_output,
        cache: CacheRequest { ttls },
        model,
    })
}

struct SingleKeyed;

impl<'de> serde::Deserialize<'de> for SingleKeyed {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SingleKeyedVisitor)
    }
}

struct SingleKeyedVisitor;

impl<'de> serde::de::Visitor<'de> for SingleKeyedVisitor {
    type Value = SingleKeyed;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JSON whose objects name each key once")
    }

    fn visit_bool<E>(self, _: bool) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_i64<E>(self, _: i64) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_u64<E>(self, _: u64) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_f64<E>(self, _: f64) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_str<E>(self, _: &str) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_unit<E>(self) -> Result<SingleKeyed, E> {
        Ok(SingleKeyed)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut items: A,
    ) -> Result<SingleKeyed, A::Error> {
        while items.next_element::<SingleKeyed>()?.is_some() {}
        Ok(SingleKeyed)
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<SingleKeyed, A::Error> {
        let mut seen = std::collections::HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key) {
                return Err(serde::de::Error::custom("a key named twice"));
            }
            map.next_value::<SingleKeyed>()?;
        }
        Ok(SingleKeyed)
    }
}

fn single_keyed(body: &[u8]) -> bool {
    serde_json::from_slice::<SingleKeyed>(body).is_ok()
}

fn lifetime(value: &Value, model: &str) -> Result<CacheTtl, ShapeError> {
    let text = value.as_str().unwrap_or_default();
    CacheTtl::parse(text).ok_or_else(|| ShapeError::UnknownLifetime {
        model: model.to_owned(),
        lifetime: value.to_string(),
    })
}

fn lifetimes(
    markable: &[&Value],
    key: &str,
    default: CacheTtl,
    model: &str,
) -> Result<Vec<CacheTtl>, ShapeError> {
    let mut found = Vec::new();
    for value in markable {
        match value.get(key) {
            None | Some(Value::Null) => {}
            Some(Value::Object(marker)) => found.push(match marker.get("ttl") {
                None | Some(Value::Null) => default,
                Some(ttl) => lifetime(ttl, model)?,
            }),
            Some(_) => found.push(default),
        }
    }
    Ok(found)
}

fn items(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    value.and_then(Value::as_array).into_iter().flatten()
}

fn anthropic_blocks<'a>(blocks: impl Iterator<Item = &'a Value>, into: &mut Vec<&'a Value>) {
    for block in blocks {
        into.push(block);
        match kind(block) {
            Some("tool_result") => anthropic_blocks(items(block.get("content")), into),
            Some("document") => {
                if let Some(source) = block
                    .get("source")
                    .filter(|source| kind(source) == Some("content"))
                {
                    anthropic_blocks(items(source.get("content")), into);
                }
            }
            _ => {}
        }
    }
}

fn anthropic_markable(json: &Value) -> Vec<&Value> {
    let mut markable = vec![json];
    markable.extend(items(json.get("tools")));
    anthropic_blocks(items(json.get("system")), &mut markable);
    for message in items(json.get("messages")) {
        anthropic_blocks(items(message.get("content")), &mut markable);
    }
    markable
}

fn openai_parts<'a>(value: &'a Value, into: &mut Vec<&'a Value>) {
    for part in items(value.get("content")).chain(items(value.get("output"))) {
        into.push(part);
    }
}

fn openai_markable(json: &Value) -> Vec<&Value> {
    let mut markable = vec![json];
    markable.extend(items(json.get("tools")));
    for item in items(json.get("input")) {
        markable.push(item);
        openai_parts(item, &mut markable);
    }
    markable
}

fn kind(value: &Value) -> Option<&str> {
    value.get("type").and_then(Value::as_str)
}

fn unknown_fields(json: &Value, known: &[&str]) -> Result<(), String> {
    let Some(map) = json.as_object() else {
        return Err("body".into());
    };
    match map.keys().find(|name| !known.contains(&name.as_str())) {
        Some(name) => Err(name.clone()),
        None => Ok(()),
    }
}

fn anthropic_inputs(json: &Value) -> Result<Inputs, String> {
    unknown_fields(json, &ANTHROPIC_FIELDS)?;
    for edit in items(json.pointer("/context_management/edits")) {
        let edit = kind(edit).unwrap_or("untyped");
        if !edit.starts_with("clear_") {
            return Err(format!("context_management.{edit}"));
        }
    }
    let mut blocks = Vec::new();
    anthropic_blocks(items(json.get("system")), &mut blocks);
    for message in items(json.get("messages")) {
        anthropic_blocks(items(message.get("content")), &mut blocks);
    }
    let mut inputs = Inputs {
        tier: tier(json, ANTHROPIC_STANDARD_TIER)?,
        tools: tool_bound(json),
        ..Inputs::default()
    };
    for block in blocks {
        if !matches!(kind(block), Some("image" | "document")) {
            continue;
        }
        let Some(source) = block.get("source") else {
            continue;
        };
        let source_kind = kind(source).unwrap_or("untyped");
        if !ANTHROPIC_INLINE_SOURCES.contains(&source_kind) {
            return Err(format!("source.{source_kind}"));
        }
        match kind(block) {
            Some("image") => inputs.images += 1,
            Some("document")
                if source_kind == "base64"
                    && source.get("media_type").and_then(Value::as_str) != Some("text/plain") =>
            {
                inputs.opaque = true
            }
            _ => {}
        }
    }
    Ok(inputs)
}

fn openai_inputs(json: &Value) -> Result<Inputs, String> {
    unknown_fields(json, &OPENAI_FIELDS)?;
    let mut inputs = Inputs {
        tier: tier(json, OPENAI_STANDARD_TIER)?,
        tools: tool_bound(json),
        ..Inputs::default()
    };
    if json
        .get("input")
        .is_some_and(|input| !input.is_string() && !input.is_array())
    {
        return Err("input".into());
    }
    for item in items(json.get("input")) {
        if kind(item) == Some("item_reference") {
            return Err("input.item_reference".into());
        }
        let mut parts = Vec::new();
        openai_parts(item, &mut parts);
        for part in parts {
            match kind(part) {
                Some("input_image") => {
                    let inline = part
                        .get("image_url")
                        .and_then(Value::as_str)
                        .is_some_and(|url| url.starts_with("data:"));
                    if !inline || part.get("file_id").is_some() {
                        return Err("input_image.reference".into());
                    }
                    inputs.images += 1;
                }
                Some("input_file") => {
                    if part.get("file_data").is_none()
                        || part.get("file_id").is_some()
                        || part.get("file_url").is_some()
                    {
                        return Err("input_file.reference".into());
                    }
                    inputs.opaque = true;
                }
                _ => {}
            }
        }
    }
    Ok(inputs)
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
                max_input_tokens: 1_000_000,
                long_context: None,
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

    fn body(provider: EgressProvider, body: &str) -> Result<RequestShape, ShapeError> {
        read_request(provider, body.as_bytes(), &table(provider))
    }

    #[test]
    fn a_field_or_input_the_egress_cannot_price_is_refused() {
        let anthropic = EgressProvider::Anthropic;
        let openai = EgressProvider::Openai;
        let refused = |provider, text: &str, wanted: &str| match body(provider, text) {
            Err(ShapeError::UnmeteredField { field, .. }) => assert_eq!(field, wanted, "{text}"),
            other => panic!("{text}: {other:?}"),
        };
        for field in [
            "speed",
            "fallbacks",
            "inference_geo",
            "container",
            "mcp_servers",
        ] {
            refused(anthropic, &format!(r#"{{"model":"m","{field}":1}}"#), field);
        }
        refused(
            anthropic,
            r#"{"model":"m","context_management":{"edits":[{"type":"compact_20260112"}]}}"#,
            "context_management.compact_20260112",
        );
        refused(
            anthropic,
            r#"{"model":"m","messages":[{"role":"user","content":[{"type":"document","source":{"type":"file","file_id":"f"}}]}]}"#,
            "source.file",
        );
        refused(
            anthropic,
            r#"{"model":"m","messages":[{"role":"user","content":[{"type":"tool_result","content":[{"type":"image","source":{"type":"url","url":"u"}}]}]}]}"#,
            "source.url",
        );
        for field in [
            "previous_response_id",
            "conversation",
            "prompt",
            "background",
        ] {
            refused(openai, &format!(r#"{{"model":"m","{field}":"x"}}"#), field);
        }
        refused(
            openai,
            r#"{"model":"m","service_tier":"priority"}"#,
            "service_tier.priority",
        );
        refused(
            openai,
            r#"{"model":"m","input":[{"type":"item_reference","id":"x"}]}"#,
            "input.item_reference",
        );
        refused(
            openai,
            r#"{"model":"m","input":[{"role":"user","content":[{"type":"input_image","image_url":"https://x"}]}]}"#,
            "input_image.reference",
        );
        refused(
            openai,
            r#"{"model":"m","input":[{"role":"user","content":[{"type":"input_file","file_id":"f"}]}]}"#,
            "input_file.reference",
        );

        let plain = r#"{"model":"m","max_tokens":5,"context_management":{"edits":[{"type":"clear_tool_uses_20250919"}]},"messages":[{"role":"user","content":[{"type":"tool_use","id":"t","name":"n","input":{"source":{"type":"url"},"cache_control":{"ttl":"2h"}}}]}]}"#;
        let shape = body(anthropic, plain).unwrap();
        assert_eq!(shape.counted_input, plain.len() as u64);
        assert!(shape.cache.ttls.is_empty());
        let image = r#"{"model":"m","messages":[{"role":"user","content":[{"type":"image","source":{"type":"base64","data":"x"}}]}]}"#;
        assert_eq!(
            body(anthropic, image).unwrap().counted_input,
            image.len() as u64 + IMAGE_TOKEN_BOUND
        );
        let pdf = r#"{"model":"m","messages":[{"role":"user","content":[{"type":"document","source":{"type":"base64","media_type":"application/pdf","data":"x"}}]}]}"#;
        assert_eq!(body(anthropic, pdf).unwrap().counted_input, 1_000_000);
        let inline = r#"{"model":"m","service_tier":"default","input":[{"role":"user","content":[{"type":"input_file","file_data":"x"}]}]}"#;
        assert_eq!(body(openai, inline).unwrap().counted_input, 1_000_000);
        let schema = r#"{"model":"m","tools":[{"type":"function","parameters":{"properties":{"prompt_cache_breakpoint":{"type":"object"}}}}]}"#;
        assert_eq!(
            body(openai, schema).unwrap().cache.ttls,
            Vec::<CacheTtl>::new()
        );
    }

    #[test]
    fn round_two_inputs_are_bounded_or_refused() {
        let anthropic = EgressProvider::Anthropic;
        let openai = EgressProvider::Openai;
        let refused = |provider, text: &str, wanted: &str| match body(provider, text) {
            Err(ShapeError::UnmeteredField { field, .. }) => assert_eq!(field, wanted, "{text}"),
            other => panic!("{text}: {other:?}"),
        };
        refused(
            openai,
            r#"{"model":"m","service_tier":"auto"}"#,
            "service_tier.auto",
        );
        refused(
            anthropic,
            r#"{"model":"m","service_tier":"auto"}"#,
            "service_tier.auto",
        );
        refused(
            anthropic,
            r#"{"model":"m","messages":[{"role":"user","content":[{"type":"document","source":{"type":"content","content":[{"type":"image","source":{"type":"url","url":"u"}}]}}]}]}"#,
            "source.url",
        );
        let schema = r#"{"model":"m","tools":[{"type":"function","parameters":{}}]}"#;
        assert_eq!(
            body(openai, schema).unwrap().counted_input,
            schema.len() as u64 + TOOLS_TOKEN_BOUND
        );
        let bash = r#"{"model":"m","tools":[{"type":"bash_20250124","name":"bash"}]}"#;
        assert_eq!(
            body(anthropic, bash).unwrap().counted_input,
            bash.len() as u64 + TOOLS_TOKEN_BOUND + BUILT_IN_TOOL_TOKEN_BOUND
        );
        let search = r#"{"model":"m","messages":[{"role":"user","content":[{"type":"search_result","source":"https://x","title":"t","content":[]}]}]}"#;
        assert!(body(anthropic, search).is_ok());
        let nested = r#"{"model":"m","messages":[{"role":"user","content":[{"type":"document","source":{"type":"content","content":[{"type":"image","source":{"type":"base64","data":"x"}}]}}]}]}"#;
        assert_eq!(
            body(anthropic, nested).unwrap().counted_input,
            nested.len() as u64 + IMAGE_TOKEN_BOUND
        );
        let codex = r#"{"model":"m","client_metadata":{"x":"y"},"input":"hi"}"#;
        assert!(body(openai, codex).is_ok());
    }

    #[test]
    fn the_egress_pins_the_standard_service_tier() {
        let anthropic = EgressProvider::Anthropic;
        let openai = EgressProvider::Openai;
        let forwarded = |provider, text: &'static str| {
            let shape = body(provider, text).unwrap();
            let sent = shape.forwarded(Bytes::from_static(text.as_bytes()));
            serde_json::from_slice::<Value>(&sent).unwrap()["service_tier"].clone()
        };
        assert_eq!(forwarded(anthropic, r#"{"model":"m"}"#), "standard_only");
        assert_eq!(
            forwarded(anthropic, " \n{\"model\":\"m\"} "),
            "standard_only"
        );
        assert_eq!(
            forwarded(openai, r#"{"model":"m","input":"hi"}"#),
            "default"
        );
        assert_eq!(
            forwarded(openai, r#"{"model":"m","service_tier":"default"}"#),
            "default"
        );
        let kept = r#"{"model":"m","service_tier":"standard_only"}"#;
        let shape = body(anthropic, kept).unwrap();
        assert_eq!(
            shape.forwarded(Bytes::from_static(kept.as_bytes())),
            Bytes::from_static(kept.as_bytes())
        );
    }

    #[test]
    fn a_body_that_names_a_key_twice_is_unreadable() {
        let twice =
            r#"{"model":"m","messages":[{"role":"user","content":"a","role":"assistant"}]}"#;
        assert_eq!(
            body(EgressProvider::Anthropic, twice),
            Err(ShapeError::NotJson)
        );
        let model = r#"{"model":"m","max_tokens":1,"model":"other"}"#;
        assert_eq!(
            body(EgressProvider::Anthropic, model),
            Err(ShapeError::NotJson)
        );
        let siblings = r#"{"model":"m","messages":[{"role":"user","content":"a"},{"role":"assistant","content":"b"}]}"#;
        assert!(body(EgressProvider::Anthropic, siblings).is_ok());
        assert!(single_keyed(
            br#"{"model":"m","a":[{"b":1},{"b":2.5,"c":null,"d":true}]}"#
        ));
    }
}
