use nessa_placement::infrastructure::schema;
use nessa_placement::infrastructure::wire::{
    self, WireDecision, WireError, WireKey, WireSnapshot, WireUpdate,
};
use nessa_placement::{
    apply, key_for_host, route, HostName, PlacementSnapshot, PlacementUpdate, RouteKey,
    MAX_CELL_REPLICAS,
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

const SCHEMA: &str = include_str!("../../../protocol/router/v1.json");

fn written_bounds(node: &Value, out: &mut Vec<u64>) {
    match node {
        Value::Object(fields) => {
            for (name, field) in fields {
                match (name.as_str(), field.as_u64()) {
                    ("maxItems", Some(bound)) => out.push(bound),
                    _ => written_bounds(field, out),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| written_bounds(item, out)),
        _ => {}
    }
}

#[test]
fn the_replica_bound_is_written_once_and_the_stores_use_the_same_number() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let mut bounds = Vec::new();
    written_bounds(&schema, &mut bounds);
    assert_eq!(bounds, vec![MAX_CELL_REPLICAS as u64]);
    assert_eq!(
        schema["$defs"]["Replicas"]["maxItems"],
        MAX_CELL_REPLICAS as u64
    );
    let cell = |count: usize| {
        let replicas: Vec<Value> = (0..count)
            .map(|index| {
                serde_json::json!({"replica": format!("r{index}"), "address": "10.0.0.1:7443", "weight": 1})
            })
            .collect();
        serde_json::json!({"kind": "cell", "cell": "eu1", "epoch": "1", "replicas": replicas})
    };
    assert!(decodes("PlacementUpdate", &cell(MAX_CELL_REPLICAS)).is_ok());
    assert!(decodes("PlacementUpdate", &cell(MAX_CELL_REPLICAS + 1)).is_err());
    assert!(in_schema("PlacementUpdate", &cell(MAX_CELL_REPLICAS)));
    assert!(!in_schema("PlacementUpdate", &cell(MAX_CELL_REPLICAS + 1)));
    let snapshot = |count: usize| {
        let mut cell = cell(count);
        cell.as_object_mut().unwrap().remove("kind");
        serde_json::json!({"deployments": [], "removed": [], "cells": [cell], "keys": []})
    };
    assert!(in_schema("PlacementSnapshot", &snapshot(MAX_CELL_REPLICAS)));
    assert!(!in_schema(
        "PlacementSnapshot",
        &snapshot(MAX_CELL_REPLICAS + 1)
    ));
}

#[test]
fn a_field_given_twice_is_refused() {
    for (def, once, twice) in [
        (
            "PlacementUpdate",
            r##"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":"1"}"##,
            r##"{"kind":"deployment","deployment":"acme","deployment":"beta","cell":"eu1","epoch":"1"}"##,
        ),
        (
            "PlacementUpdate",
            r##"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":"1"}"##,
            r##"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":"1","epoch":"1"}"##,
        ),
        (
            "RouteKey",
            r##"{"kind":"deployment","deployment":"acme"}"##,
            r##"{"kind":"host","kind":"deployment","deployment":"acme"}"##,
        ),
        (
            "RouteDecision",
            r##"{"kind":"forward","cell":"eu1","replica":"a"}"##,
            r##"{"kind":"forward","cell":"us1","cell":"eu1","replica":"a"}"##,
        ),
        (
            "ResolveRequest",
            r##"{"key":{"kind":"deployment","deployment":"acme"},"atLeast":"2"}"##,
            r##"{"key":{"kind":"deployment","deployment":"acme","deployment":"beta"},"atLeast":"2"}"##,
        ),
        (
            "ResolveResponse",
            r##"{"placement":null}"##,
            r##"{"placement":null,"placement":null}"##,
        ),
        (
            "ResolveResponse",
            r##"{"placement":null}"##,
            r##"{"placement":null,"\u0070lacement":null}"##,
        ),
    ] {
        assert!(decodes_text(def, once), "{once}");
        assert!(!decodes_text(def, twice), "{twice}");
    }
    assert!(schema::Schema::read(r##"{"$defs":{"X":{"type":"null","type":"string"}}}"##).is_err());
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

fn decodes_text(def: &str, text: &str) -> bool {
    match def {
        "RouteKey" => wire::decode_key(text).is_ok(),
        "PlacementUpdate" => wire::decode_update(text).is_ok(),
        "PlacementSnapshot" => wire::decode_snapshot(text).is_ok(),
        "RouteDecision" => wire::decode_decision(text).is_ok(),
        "ResolveRequest" => wire::decode_resolve_request(text).is_ok(),
        "ResolveResponse" => wire::decode_resolve_response(text).is_ok(),
        other => panic!("no decoder for {other}"),
    }
}

#[test]
fn a_value_inside_the_parser_wrapper_is_refused_however_the_key_is_spelled() {
    let spellings = [
        WRAPPER.to_owned(),
        WRAPPER.replace('$', "\\u0024"),
        WRAPPER.replace('R', "\\u0052"),
        "$serde_json::private::Number".to_owned(),
    ];
    for case in vectors().wire.iter().filter(|case| case.decoder) {
        assert!(decodes_text(&case.def, &case.value.to_string()));
        for key in &spellings {
            let inner = Value::from(case.value.to_string());
            let text = format!("{{\"{key}\":{inner}}}");
            assert!(!decodes_text(&case.def, &text), "{}: {text}", case.name);
        }
    }
    for key in &spellings {
        for text in [
            format!(r##"{{"kind":"deployment","deployment":{{"{key}":"\"acme\""}}}}"##),
            format!(r##"{{"kind":"deployment","deployment":{{"{key}":"acme"}}}}"##),
        ] {
            assert!(!decodes_text("RouteKey", &text), "{text}");
        }
        for text in [
            format!(r##"{{"placement":{{"{key}":"null"}}}}"##),
            format!(r##"{{"{key}":"{{\"placement\":null}}"}}"##),
        ] {
            assert!(!decodes_text("ResolveResponse", &text), "{text}");
        }
    }
    assert!(decodes_text("ResolveResponse", r##"{"placement":null}"##));
}

#[test]
fn a_schema_the_reader_cannot_follow_is_refused_when_it_is_read() {
    let read = |defs: &str| schema::Schema::read(&format!(r##"{{"$defs":{defs}}}"##)).map(drop);
    assert!(read(r##"{"X":{"type":"string","minLength":1}}"##).is_ok());
    for defs in [
        r##"{"X":{"oneOf":[{"type":"string"},{"type":"string","format":"date"}]}}"##,
        r##"{"X":{"oneOf":[{"type":"string"},{"type":["string","null"]}]}}"##,
        r##"{"X":{"required":"a"}}"##,
        r##"{"X":{"pattern":7}}"##,
        r##"{"X":{"pattern":"("}}"##,
        r##"{"X":{"properties":{"a":{"frobnicate":1}}}}"##,
        r##"{"X":{"items":{"anyOf":[]}}}"##,
        r##"{"X":{"additionalProperties":true}}"##,
        r##"{"X":{"type":"number"}}"##,
        r##"{"X":{"minLength":-1}}"##,
        r##"{"X":{"$ref":"#/$defs/Y"}}"##,
        r##"{"X":{"$ref":"other.json"}}"##,
        r##"{"X":[]}"##,
        r##"{"X":{"$ref":"#/$defs/X"}}"##,
        r##"{"X":{"items":{"$ref":"#/$defs/Y"}},"Y":{"oneOf":[{"$ref":"#/$defs/X"}]}}"##,
        r##"{"X":{"$ref":"#/$defs/Y/properties/a"},"Y/properties/a":{"type":"null"}}"##,
        r##"{"X":{"pattern":"^\\d$"}}"##,
        r##"{"X":{"pattern":"^\\w$"}}"##,
        r##"{"X":{"pattern":"^.$"}}"##,
        r##"{"X":{"pattern":"(?i)^a$"}}"##,
        r##"{"X":{"pattern":"^a\\z"}}"##,
        r##"{"X":{"pattern":"^[[:alpha:]]$"}}"##,
        r##"{"X":{"pattern":"^a$|b"}}"##,
        r##"{"X":{"pattern":"^é$"}}"##,
    ] {
        assert!(read(defs).is_err(), "{defs}");
    }
    assert!(schema::Schema::read(r##"{"$defs":{},"type":"object"}"##).is_err());
    assert!(schema::Schema::read(r##"{"title":"x"}"##).is_err());
    assert!(schema::Schema::read(
        r##"{"$defs":{},"$schema":"http://json-schema.org/draft-07/schema#"}"##
    )
    .is_err());
    assert!(read(r##"{"X":{"pattern":"^[a-z0-9.\\[\\]:-]+(\\.[a-z]{0,3})?$"}}"##).is_ok());
}

#[test]
fn the_reader_measures_as_the_schema_language_does() {
    let reader = schema::Schema::read(
        r##"{"$defs":{
            "Two":{"type":"string","minLength":2,"maxLength":2},
            "Pair":{"type":"array","minItems":1,"maxItems":2,"items":{"$ref":"#/$defs/Two"}},
            "Either":{"oneOf":[{"type":"string"},{"maxLength":1}]},
            "One":{"const":1},
            "Kind":{"enum":["a",2]},
            "Flag":{"type":"boolean"},
            "Empty":{"type":"object","additionalProperties":false},
            "Whole":{"oneOf":[{"const":1},{"type":"integer"}]}
        }}"##,
    )
    .unwrap();
    let takes = |def: &str, value: Value| reader.accepts(def, &value).is_ok();
    assert!(takes("Two", "ab".into()));
    assert!(takes("Two", "éé".into()));
    assert!(!takes("Two", "é".into()));
    assert!(!takes("Two", "😀".into()));
    assert!(!takes("Two", "abc".into()));
    assert!(takes("Pair", serde_json::json!(["ab", "cd"])));
    assert!(!takes("Pair", serde_json::json!([])));
    assert!(!takes("Pair", serde_json::json!(["ab", "cd", "ef"])));
    assert!(!takes("Pair", serde_json::json!(["a"])));
    assert!(takes("Either", "ab".into()));
    assert!(!takes("Either", "a".into()));
    assert!(takes("Either", 7.into()));
    assert!(takes("One", 1.into()));
    assert!(takes("One", serde_json::json!(1.0)));
    assert!(!takes("One", 2.into()));
    assert!(!takes("One", "1".into()));
    assert!(!takes("One", true.into()));
    assert!(takes("Kind", "a".into()));
    assert!(takes("Kind", serde_json::json!(2.0)));
    assert!(!takes("Kind", "b".into()));
    assert!(takes("Flag", false.into()));
    assert!(!takes("Flag", 0.into()));
    assert!(takes("Empty", serde_json::json!({})));
    assert!(!takes("Empty", serde_json::json!({"a": 1})));
    assert!(!takes("Whole", serde_json::json!(1.0)));
    assert!(takes("Whole", 2.into()));
}
