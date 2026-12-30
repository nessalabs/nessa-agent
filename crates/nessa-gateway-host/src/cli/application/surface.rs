use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock};

const CATALOG_JSONS: &[&str] = &[
    include_str!("../../../../../protocol/product/areas/people/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/machines/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/sessions/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/work/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/cloud/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/desk/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/services/surface-catalog.generated.json"),
    include_str!("../../../../../protocol/product/areas/databases/surface-catalog.generated.json"),
];
const SCHEMA_JSON: &str = nessa_product_values::schema::V1_JSON;

struct Method {
    name: String,
    params: Option<String>,
    grant: Option<String>,
    read_only: bool,
    destructive: bool,
}

struct Catalog {
    methods: Vec<Method>,
    excluded: HashMap<String, String>,
    defs: Map<String, Value>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let schema: Value = serde_json::from_str(SCHEMA_JSON).expect("product schema is JSON");
        let defs = schema["$defs"]
            .as_object()
            .expect("product schema defines $defs")
            .clone();
        let mut methods = Vec::new();
        let mut excluded = HashMap::new();
        for raw in CATALOG_JSONS {
            let document: Value = serde_json::from_str(raw).expect("surface catalog is JSON");
            for method in document["methods"]
                .as_array()
                .expect("surface catalog lists methods")
            {
                methods.push(Method {
                    name: method["name"].as_str().expect("method name").to_owned(),
                    params: method["params"].as_str().map(str::to_owned),
                    grant: method["grant"].as_str().map(str::to_owned),
                    read_only: method["readOnly"].as_bool().expect("readOnly"),
                    destructive: method["destructive"].as_bool().expect("destructive"),
                });
            }
            for entry in document["excluded"]
                .as_array()
                .expect("surface catalog lists exclusions")
            {
                excluded.insert(
                    entry["method"]
                        .as_str()
                        .expect("excluded method")
                        .to_owned(),
                    entry["reason"]
                        .as_str()
                        .expect("exclusion reason")
                        .to_owned(),
                );
            }
        }
        Catalog {
            methods,
            excluded,
            defs,
        }
    })
}

pub struct Prepared {
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareError {
    Unknown,
    Excluded { reason: String },
    Invalid,
}

pub fn prepare(method: &str, params: &Value) -> Result<Prepared, PrepareError> {
    let catalog = catalog();
    if let Some(reason) = catalog.excluded.get(method) {
        return Err(PrepareError::Excluded {
            reason: reason.clone(),
        });
    }
    let Some(found) = catalog.methods.iter().find(|entry| entry.name == method) else {
        return Err(PrepareError::Unknown);
    };
    if !params_match(found, params) {
        return Err(PrepareError::Invalid);
    }
    Ok(Prepared {
        method: found.name.clone(),
        params: params.clone(),
    })
}

pub fn tools() -> Vec<Value> {
    catalog()
        .methods
        .iter()
        .map(|method| {
            json!({
                "name": method.name,
                "description": description(method),
                "inputSchema": input_schema(method),
                "annotations": {
                    "readOnlyHint": method.read_only,
                    "destructiveHint": method.destructive,
                },
            })
        })
        .collect()
}

fn description(method: &Method) -> String {
    let grant = match &method.grant {
        Some(grant) => format!("Cedar asks for {grant}."),
        None => "The session admits it before Cedar is asked.".to_owned(),
    };
    let written = method.params.as_ref().and_then(|name| {
        catalog().defs.get(name).and_then(|schema| {
            schema
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
    });
    match written {
        Some(text) => format!("{text} {grant}"),
        None => format!("Gateway method {}. {grant}", method.name),
    }
}

fn input_schema(method: &Method) -> Value {
    let Some(params) = &method.params else {
        return empty_object();
    };
    let Some(root) = catalog().defs.get(params).cloned() else {
        return empty_object();
    };
    let mut schema = root;
    schema
        .as_object_mut()
        .map(|fields| fields.insert("type".to_owned(), json!("object")));
    let mut nested = reachable(params);
    nested.remove(params);
    if !nested.is_empty() {
        schema["$defs"] = Value::Object(nested);
    }
    schema
}

fn empty_object() -> Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false,
    })
}

fn reachable(root: &str) -> Map<String, Value> {
    let defs = &catalog().defs;
    let mut needed = BTreeSet::new();
    let mut pending = vec![root.to_owned()];
    while let Some(name) = pending.pop() {
        if !needed.insert(name.clone()) {
            continue;
        }
        let Some(schema) = defs.get(&name) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        collect_refs(schema, &mut refs);
        pending.extend(refs);
    }
    needed
        .into_iter()
        .filter_map(|name| defs.get(&name).map(|schema| (name, schema.clone())))
        .collect()
}

fn collect_refs(node: &Value, into: &mut BTreeSet<String>) {
    match node {
        Value::Array(items) => {
            for item in items {
                collect_refs(item, into);
            }
        }
        Value::Object(map) => {
            if let Some(name) = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("#/$defs/"))
            {
                into.insert(name.to_owned());
            }
            for value in map.values() {
                collect_refs(value, into);
            }
        }
        _ => {}
    }
}

fn params_match(method: &Method, params: &Value) -> bool {
    let schema = input_schema(method);
    let mut validators = validators().lock().expect("validator cache");
    if !validators.contains_key(&method.name) {
        let compiled = match nessa_product_codecs::schema::compile(&schema) {
            Ok(compiled) => compiled,
            Err(error) => {
                tracing::error!(method = %method.name, %error, "method schema did not compile");
                return false;
            }
        };
        validators.insert(method.name.clone(), compiled);
    }
    validators
        .get(&method.name)
        .expect("validator just stored")
        .is_valid(params)
}

fn validators() -> &'static Mutex<HashMap<String, jsonschema::Validator>> {
    static VALIDATORS: OnceLock<Mutex<HashMap<String, jsonschema::Validator>>> = OnceLock::new();
    VALIDATORS.get_or_init(|| Mutex::new(HashMap::new()))
}
