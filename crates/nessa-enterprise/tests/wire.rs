use nessa_enterprise::domain::Refusal;
use nessa_enterprise::infrastructure::wire::{
    decode_request, decode_response, encode_response, ErrorCode,
};
use serde::Deserialize;
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../protocol/enterprise/v1.json");
const VECTORS: &str = include_str!("../../../protocol/enterprise/vectors.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    version: u8,
    wire: Vec<WireCase>,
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

fn schema() -> Value {
    serde_json::from_str(SCHEMA).unwrap()
}

fn validator(schema: &Value, def: &str) -> jsonschema::Validator {
    let mut wrapped = schema.clone();
    wrapped["$ref"] = Value::String(format!("#/$defs/{def}"));
    jsonschema::validator_for(&wrapped).unwrap()
}

#[test]
fn the_decoder_and_the_schema_agree_with_every_wire_case() {
    let schema = schema();
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    assert_eq!(vectors.version, 1);
    for case in vectors.wire {
        let text = case.value.to_string();
        assert_eq!(
            validator(&schema, &case.def).is_valid(&case.value),
            case.schema,
            "schema: {}",
            case.name
        );
        let decoded = match case.def.as_str() {
            "Request" => decode_request(&text).map(|_| ()),
            "Response" => decode_response(&text).map(|_| ()),
            other => panic!("no decoder for {other}"),
        };
        assert_eq!(
            decoded.is_ok(),
            case.decoder,
            "decoder: {} ({decoded:?})",
            case.name
        );
    }
}

#[test]
fn every_decoded_response_encodes_back_to_the_same_frame() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    for case in vectors
        .wire
        .into_iter()
        .filter(|case| case.def == "Response" && case.decoder)
    {
        let response = decode_response(&case.value.to_string()).unwrap();
        assert_eq!(encode_response(&response), case.value, "{}", case.name);
    }
}

#[test]
fn the_wire_names_every_refusal_the_rule_has() {
    let schema = schema();
    let codes: Vec<String> = schema["$defs"]["ErrorCode"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap().to_owned())
        .collect();
    let ours: Vec<String> = ErrorCode::all()
        .into_iter()
        .map(|code| code.as_str().to_owned())
        .collect();
    assert_eq!(codes, ours);
    assert!(Refusal::ALL
        .iter()
        .all(|refusal| codes.contains(&refusal.as_str().to_owned())));
}

fn person_number(index: usize) -> String {
    let letters: String = (0..26)
        .rev()
        .map(|place| {
            char::from(
                b"abcdefghijklmnopqrstuvwxyz234567"[index.checked_shr(5 * place).unwrap_or(0) & 31],
            )
        })
        .collect();
    format!("pe_{letters}")
}

#[test]
fn the_decoder_and_the_schema_refuse_a_join_listing_one_past_the_people_bound() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let mut request = vectors
        .wire
        .into_iter()
        .find(|case| case.name == "join")
        .unwrap()
        .value;
    let joining = request["params"]["acceptance"]["people"][0].clone();
    let people: Vec<Value> = (0..10_001)
        .map(|index| {
            let mut person = joining.clone();
            person["person"] = Value::String(person_number(index));
            person
        })
        .collect();
    request["params"]["acceptance"]["people"] = Value::Array(people);
    assert!(!validator(&schema(), "Request").is_valid(&request));
    assert!(decode_request(&request.to_string()).is_err());
}

fn oversized_publication(field: &str, count: usize) -> Value {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let mut request = vectors
        .wire
        .into_iter()
        .find(|case| case.name == "publish")
        .unwrap()
        .value;
    let person = |index: usize| {
        let letters: String = (0..26)
            .rev()
            .map(|place| {
                char::from(
                    b"abcdefghijklmnopqrstuvwxyz234567"
                        [index.checked_shr(5 * place).unwrap_or(0) & 31],
                )
            })
            .collect();
        format!("pe_{letters}")
    };
    let items: Vec<Value> = (0..count)
        .map(|index| match field {
            "teams" => serde_json::json!({"group": format!("g{index}"), "name": "Team"}),
            "needs" => serde_json::json!({"kind": "person", "person": person(index)}),
            _ => Value::String(person(index)),
        })
        .collect();
    request["params"]["publication"][field] = Value::Array(items);
    request
}

#[test]
fn the_decoder_and_the_schema_refuse_one_past_each_publication_bound() {
    let schema = schema();
    let request = validator(&schema, "Request");
    for (field, bound) in [("members", 10_000), ("needs", 10_000), ("teams", 1_000)] {
        assert!(
            request.is_valid(&oversized_publication(field, bound)),
            "{field}: the schema accepts the bound"
        );
        let value = oversized_publication(field, bound + 1);
        assert!(!request.is_valid(&value), "{field}: the schema refuses");
        assert!(
            decode_request(&value.to_string()).is_err(),
            "{field}: the decoder refuses"
        );
    }
}
