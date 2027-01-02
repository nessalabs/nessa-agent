use jsonschema::{Registry, Resource, Validator};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const PROVIDER: &str = include_str!("../../../../protocol/providers/mcp/v1.json");
const PROVIDER_ID: &str = "nessa://protocol/providers/mcp/v1";

pub const TOOLS: [&str; 7] = [
    "provider_describe",
    "provider_open",
    "provider_changed",
    "provider_visible",
    "provider_read",
    "provider_comment",
    "provider_react",
];

pub struct Tool {
    pub input: Validator,
    pub output: Validator,
    pub input_schema: Value,
    pub output_schema: Value,
}

pub struct Contract {
    pub tools: HashMap<&'static str, Tool>,
}

impl Contract {
    pub fn load() -> Option<Self> {
        let product = nessa_product_values::schema::area_schema(
            "work",
            nessa_contract_work::schema::SCHEMA_JSON,
        );
        let provider: Value = serde_json::from_str(PROVIDER).ok()?;
        let documents: HashMap<String, Value> = [&product, &provider]
            .into_iter()
            .map(|document| Some((document["$id"].as_str()?.to_owned(), document.clone())))
            .collect::<Option<_>>()?;
        let mut registry = Registry::new();
        for (id, document) in &documents {
            registry = registry
                .add(id, Resource::from_contents(document.clone()))
                .ok()?;
        }
        let registry = registry.prepare().ok()?;
        let compile = |def: &str| {
            jsonschema::options()
                .offline()
                .with_registry(&registry)
                .build(&json!({"$ref": format!("{PROVIDER_ID}#/$defs/{def}")}))
                .ok()
        };
        let mut tools = HashMap::new();
        for name in TOOLS {
            let input = format!("{name}.input");
            let output = format!("{name}.output");
            tools.insert(
                name,
                Tool {
                    input: compile(&input)?,
                    output: compile(&output)?,
                    input_schema: bundled(&documents, PROVIDER_ID, &input, 0)?,
                    output_schema: bundled(&documents, PROVIDER_ID, &output, 0)?,
                },
            );
        }
        Some(Self { tools })
    }
}

fn bundled(documents: &HashMap<String, Value>, base: &str, def: &str, depth: u8) -> Option<Value> {
    let node = documents.get(base)?.get("$defs")?.get(def)?;
    resolve(documents, base, node, depth)
}

fn resolve(
    documents: &HashMap<String, Value>,
    base: &str,
    node: &Value,
    depth: u8,
) -> Option<Value> {
    if depth > 32 {
        return None;
    }
    match node {
        Value::Array(items) => items
            .iter()
            .map(|item| resolve(documents, base, item, depth))
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        Value::Object(object) => {
            if let Some(reference) = object.get("$ref").and_then(Value::as_str) {
                let (target, pointer) = reference.split_once('#')?;
                let document = if target.is_empty() { base } else { target };
                let def = pointer.strip_prefix("/$defs/")?;
                return bundled(documents, document, def, depth + 1);
            }
            let mut resolved = Map::new();
            for (key, value) in object {
                resolved.insert(key.clone(), resolve(documents, base, value, depth)?);
            }
            Some(Value::Object(resolved))
        }
        other => Some(other.clone()),
    }
}
