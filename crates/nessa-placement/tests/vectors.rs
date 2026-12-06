use nessa_placement::infrastructure::schema;
use nessa_placement::infrastructure::wire::{
    self, WireDecision, WireError, WireKey, WireSnapshot, WireUpdate,
};
use nessa_placement::{
    apply, key_for_host, route, HostName, PlacementSnapshot, PlacementUpdate, RouteKey,
};
use serde::Deserialize;
use serde_json::Value;

const WRAPPER: &str = "$serde_json::private::RawValue";
const VECTORS: &str = include_str!("../../../protocol/router/vectors.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    version: u8,
    hosts: Vec<HostCase>,
    apply: Vec<ApplyCase>,
    route: Vec<RouteCase>,
    wire: Vec<WireCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostCase {
    name: String,
    raw: String,
    domain: String,
    key: Option<WireKey>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyCase {
    name: String,
    updates: Vec<WireUpdate>,
    moved: Vec<bool>,
    snapshot: WireSnapshot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteCase {
    name: String,
    updates: Vec<WireUpdate>,
    key: WireKey,
    pick: String,
    decision: WireDecision,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCase {
    name: String,
    def: String,
    value: Value,
    schema: bool,
    decoder: bool,
}

fn vectors() -> Vectors {
    serde_json::from_str(VECTORS).unwrap()
}

fn applied(updates: &[WireUpdate]) -> (PlacementSnapshot, Vec<bool>) {
    let mut cache = PlacementSnapshot::default();
    let moved = updates
        .iter()
        .map(|update| {
            let read: PlacementUpdate = update.try_into().unwrap();
            assert_eq!(&WireUpdate::from(&read), update);
            apply(&mut cache, read)
        })
        .collect();
    (cache, moved)
}

fn decodes(def: &str, value: &Value) -> Result<(), WireError> {
    let text = value.to_string();
    match def {
        "RouteKey" => wire::decode_key(&text).map(drop),
        "PlacementUpdate" => wire::decode_update(&text).map(drop),
        "PlacementSnapshot" => wire::decode_snapshot(&text).map(drop),
        "RouteDecision" => wire::decode_decision(&text).map(drop),
        "ResolveRequest" => wire::decode_resolve_request(&text).map(drop),
        "ResolveResponse" => wire::decode_resolve_response(&text).map(drop),
        other => panic!("no decoder for {other}"),
    }
}

fn in_schema(def: &str, value: &Value) -> bool {
    schema::router().accepts(def, value).is_ok()
}

#[test]
fn the_shared_vectors_hold() {
    let vectors = vectors();
    assert_eq!(vectors.version, 1);
    for case in &vectors.hosts {
        let domain = HostName::new(case.domain.as_str()).unwrap();
        let key = key_for_host(&case.raw, &domain);
        assert_eq!(key.as_ref().map(WireKey::from), case.key, "{}", case.name);
    }
    for case in &vectors.apply {
        let (cache, moved) = applied(&case.updates);
        assert_eq!(moved, case.moved, "{}", case.name);
        assert_eq!(WireSnapshot::from(&cache), case.snapshot, "{}", case.name);
        let read: PlacementSnapshot = (&case.snapshot).try_into().unwrap();
        assert_eq!(read, cache, "{}", case.name);
    }
    for case in &vectors.route {
        let (cache, _) = applied(&case.updates);
        let key: RouteKey = (&case.key).try_into().unwrap();
        let pick: u64 = case.pick.parse().unwrap();
        assert_eq!(
            WireDecision::from(&route(&cache, &key, pick)),
            case.decision,
            "{}",
            case.name
        );
    }
}

#[test]
fn the_decoder_accepts_exactly_what_the_wire_cases_say() {
    for case in vectors().wire {
        let decoded = decodes(&case.def, &case.value);
        assert_eq!(decoded.is_ok(), case.decoder, "{}: {decoded:?}", case.name);
        assert_eq!(
            in_schema(&case.def, &case.value),
            case.schema,
            "{}: the schema reader agrees with the case",
            case.name
        );
        assert!(case.schema || !case.decoder, "{}", case.name);
    }
}

#[test]
fn a_cell_of_more_than_1024_replicas_is_refused() {
    let cell = |count: usize| {
        let replicas: Vec<Value> = (0..count)
            .map(|index| {
                serde_json::json!({"replica": format!("r{index}"), "address": "10.0.0.1:7443", "weight": 1})
            })
            .collect();
        serde_json::json!({"kind": "cell", "cell": "eu1", "epoch": "1", "replicas": replicas})
    };
    assert!(decodes("PlacementUpdate", &cell(1024)).is_ok());
    assert!(decodes("PlacementUpdate", &cell(1025)).is_err());
}

fn mutations(value: &Value, out: &mut Vec<Value>, rebuild: &dyn Fn(Value) -> Value) {
    match value {
        Value::Object(fields) => {
            out.push(rebuild(Value::Array(fields.values().cloned().collect())));
            let mut extra = fields.clone();
            extra.insert("unknown".into(), Value::Bool(true));
            out.push(rebuild(Value::Object(extra)));
            for (name, field) in fields {
                let mut without = fields.clone();
                without.remove(name);
                out.push(rebuild(Value::Object(without)));
                let inner = |next: Value| {
                    let mut with = fields.clone();
                    with.insert(name.clone(), next);
                    rebuild(Value::Object(with))
                };
                mutations(field, out, &inner);
            }
        }
        Value::Array(items) => {
            out.push(rebuild(Value::Object(Default::default())));
            for (index, item) in items.iter().enumerate() {
                let inner = |next: Value| {
                    let mut with = items.clone();
                    with[index] = next;
                    rebuild(Value::Array(with))
                };
                mutations(item, out, &inner);
            }
        }
        Value::String(text) => {
            out.push(rebuild(Value::from(7)));
            out.push(rebuild(Value::Array(vec![Value::from(text.as_str())])));
            out.push(rebuild(serde_json::json!({ WRAPPER: format!("{value}") })));
            for other in [
                "", " ", "A b", "é", "0", "00", "-1", "a..b", ".", "x:0", "x:65536",
            ] {
                out.push(rebuild(Value::from(format!("{text}{other}"))));
                out.push(rebuild(Value::from(format!("{other}{text}"))));
                out.push(rebuild(Value::from(other)));
            }
        }
        Value::Number(number) => {
            out.push(rebuild(Value::from(number.to_string())));
            out.push(rebuild(Value::Bool(true)));
        }
        Value::Null => out.push(rebuild(Value::from(0))),
        Value::Bool(_) => {}
    }
}

#[test]
fn a_changed_value_is_decoded_only_if_the_schema_takes_it() {
    let mut tried = 0;
    let mut refused = 0;
    for case in vectors().wire.iter().filter(|case| case.decoder) {
        let mut changed = Vec::new();
        mutations(&case.value, &mut changed, &|next| next);
        for value in changed {
            tried += 1;
            let decoded = decodes(&case.def, &value).is_ok();
            let wrapped = value.to_string().contains(WRAPPER);
            assert!(
                !decoded || (in_schema(&case.def, &value) && !wrapped),
                "{}: accepted {value}",
                case.name
            );
            refused += usize::from(!decoded);
        }
    }
    assert!(tried > 1000, "{tried}");
    assert!(refused * 2 > tried, "{refused} of {tried}");
}

#[test]
fn a_value_the_parser_would_unwrap_is_refused() {
    for case in vectors().wire.iter().filter(|case| case.decoder) {
        let text = format!("{{\"{WRAPPER}\":{}}}", Value::from(case.value.to_string()));
        let read = match case.def.as_str() {
            "RouteKey" => wire::decode_key(&text).map(drop),
            "PlacementUpdate" => wire::decode_update(&text).map(drop),
            "PlacementSnapshot" => wire::decode_snapshot(&text).map(drop),
            "RouteDecision" => wire::decode_decision(&text).map(drop),
            "ResolveRequest" => wire::decode_resolve_request(&text).map(drop),
            _ => wire::decode_resolve_response(&text).map(drop),
        };
        assert!(read.is_err(), "{}", case.name);
    }
}
