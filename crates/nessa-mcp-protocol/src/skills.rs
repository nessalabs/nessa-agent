//! What an MCP server says about its skills (SEP-2640,
//! `io.modelcontextprotocol/skills`): its capabilities, and the answers to the
//! skills and resource methods, from a static catalog.
use base64::Engine;
use nessa_agent_domain::mcp_skills::{
    FrontmatterValue, SkillCatalog, SkillEntry, SkillResources, EXTENSION,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Default page size for server-side `skills/list` responses.
const DEFAULT_PAGE_SIZE: usize = 64;
/// Default list-cache TTL (5 minutes) advertised on static skill responses.
const STATIC_CACHE_TTL_MS: u64 = 300_000;

/// Add SEP-2640 `resources` and `extensions["io.modelcontextprotocol/skills"]`
/// entries to a server's `initialize` capabilities object.
pub fn insert_server_skills_capabilities(capabilities: &mut Map<String, Value>) {
    capabilities
        .entry("resources".to_owned())
        .or_insert_with(|| json!({}));
    let extensions = capabilities
        .entry("extensions".to_owned())
        .or_insert_with(|| json!({}));
    if let Some(ext_map) = extensions.as_object_mut() {
        ext_map.insert(EXTENSION.to_owned(), json!({ "directoryRead": true }));
    }
}

/// Handle a SEP-2640 or base `resources/*` JSON-RPC method against a static
/// [`SkillCatalog`].
///
/// Returns `None` for methods outside this surface (`initialize`, `tools/*`,
/// etc.). Returns `Some(Ok(result))` or `Some(Err((json_rpc_code, message)))`
/// for `skills/list`, `skills/get`, `resources/list`, `resources/read`, and
/// `resources/directory/read`.
pub fn handle_skill_method(
    catalog: &SkillCatalog,
    method: &str,
    params: &Value,
) -> Option<Result<Value, (i64, String)>> {
    match method {
        "skills/list" => Some(handle_skills_list(catalog, params)),
        "skills/get" => Some(handle_skills_get(catalog, params)),
        "resources/list" => Some(Ok(handle_resources_list(catalog))),
        "resources/read" => Some(handle_resources_read(catalog, params)),
        "resources/directory/read" => Some(handle_directory_read(catalog, params)),
        _ => None,
    }
}

fn handle_skills_list(catalog: &SkillCatalog, params: &Value) -> Result<Value, (i64, String)> {
    let entries = catalog.entries();
    let offset = match params.get("cursor") {
        None | Some(Value::Null) => 0usize,
        Some(Value::String(cursor)) => cursor
            .parse::<usize>()
            .ok()
            .filter(|idx| *idx <= entries.len())
            .ok_or_else(|| (-32602, "invalid skills/list cursor".to_owned()))?,
        Some(_) => return Err((-32602, "skills/list cursor must be a string".to_owned())),
    };
    let end = (offset + DEFAULT_PAGE_SIZE).min(entries.len());
    let skills: Vec<Value> = entries[offset..end]
        .iter()
        .map(encode_skill_entry)
        .collect();
    let mut result = Map::new();
    result.insert("resultType".to_owned(), json!("complete"));
    result.insert("skills".to_owned(), Value::Array(skills));
    result.insert("ttlMs".to_owned(), json!(STATIC_CACHE_TTL_MS));
    result.insert("cacheScope".to_owned(), json!("public"));
    if end < entries.len() {
        result.insert("nextCursor".to_owned(), json!(end.to_string()));
    }
    Ok(Value::Object(result))
}

fn handle_skills_get(catalog: &SkillCatalog, params: &Value) -> Result<Value, (i64, String)> {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return Err((-32602, "skills/get requires a string uri".to_owned()));
    };
    let Some(entry) = catalog.get(uri) else {
        return Err((-32602, format!("unknown skill uri: {uri}")));
    };
    Ok(json!({
        "resultType": "complete",
        "skill": encode_skill_entry(entry),
        "ttlMs": STATIC_CACHE_TTL_MS,
        "cacheScope": "public",
    }))
}

fn handle_resources_list(catalog: &SkillCatalog) -> Value {
    let resources: Vec<Value> = catalog
        .list_resources()
        .into_iter()
        .map(|(uri, name, description, mime_type)| {
            let mut obj = Map::new();
            obj.insert("uri".to_owned(), json!(uri));
            obj.insert("name".to_owned(), json!(name));
            if let Some(desc) = description {
                obj.insert("description".to_owned(), json!(desc));
            }
            obj.insert("mimeType".to_owned(), json!(mime_type));
            Value::Object(obj)
        })
        .collect();
    json!({
        "resultType": "complete",
        "resources": resources,
        "ttlMs": STATIC_CACHE_TTL_MS,
        "cacheScope": "public",
    })
}

fn handle_resources_read(catalog: &SkillCatalog, params: &Value) -> Result<Value, (i64, String)> {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return Err((-32602, "resources/read requires a string uri".to_owned()));
    };
    let Some((res_uri, mime_type, bytes)) = catalog.read_resource(uri) else {
        return Err((-32602, format!("unknown resource uri: {uri}")));
    };
    let item = match std::str::from_utf8(bytes) {
        Ok(text) => json!({
            "uri": res_uri,
            "mimeType": mime_type,
            "text": text,
        }),
        Err(_) => json!({
            "uri": res_uri,
            "mimeType": mime_type,
            "blob": base64::engine::general_purpose::STANDARD.encode(bytes),
        }),
    };
    Ok(json!({
        "resultType": "complete",
        "contents": [item],
        "ttlMs": STATIC_CACHE_TTL_MS,
        "cacheScope": "public",
    }))
}

fn handle_directory_read(catalog: &SkillCatalog, params: &Value) -> Result<Value, (i64, String)> {
    let Some(uri) = params.get("uri").and_then(Value::as_str) else {
        return Err((
            -32602,
            "resources/directory/read requires a string uri".to_owned(),
        ));
    };
    let children = catalog
        .read_directory(uri)
        .map_err(|err| (-32602, err.to_string()))?;
    let resources: Vec<Value> = children
        .iter()
        .map(|child| {
            json!({
                "uri": child.uri,
                "name": child.name,
                "mimeType": child.mime_type,
            })
        })
        .collect();
    Ok(json!({
        "resultType": "complete",
        "resources": resources,
        "ttlMs": STATIC_CACHE_TTL_MS,
        "cacheScope": "public",
    }))
}

/// Encode a [`SkillEntry`] into its SEP-2640 JSON shape.
fn encode_skill_entry(entry: &SkillEntry) -> Value {
    let resources = match entry.resources() {
        SkillResources::Dynamic => json!("dynamic"),
        SkillResources::Manifest(files) => Value::Array(
            files
                .iter()
                .map(|file| {
                    json!({
                        "uri": file.uri().as_str(),
                        "digest": file.digest().as_str(),
                        "size": file.size(),
                    })
                })
                .collect(),
        ),
    };
    json!({
        "uri": entry.uri().as_str(),
        "frontmatter": frontmatter_to_json(entry.frontmatter().fields()),
        "resources": resources,
    })
}

fn frontmatter_to_json(fields: &BTreeMap<String, FrontmatterValue>) -> Value {
    let mut map = Map::new();
    for (k, v) in fields {
        map.insert(k.clone(), fm_value_to_json(v));
    }
    Value::Object(map)
}

fn fm_value_to_json(value: &FrontmatterValue) -> Value {
    match value {
        FrontmatterValue::Null => Value::Null,
        FrontmatterValue::Bool(b) => Value::Bool(*b),
        FrontmatterValue::Integer(n) => json!(*n),
        FrontmatterValue::String(s) => Value::String(s.clone()),
        FrontmatterValue::Sequence(items) => {
            Value::Array(items.iter().map(fm_value_to_json).collect())
        }
        FrontmatterValue::Mapping(map) => frontmatter_to_json(map),
    }
}
