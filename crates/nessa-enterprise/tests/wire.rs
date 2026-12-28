use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::{
    org_statement::{MAX_ORG_KEYS, MAX_STATEMENT_BYTES},
    MAX_EMAIL_BYTES, MAX_GROUP_NAME_CHARS, MAX_IDENTIFIER_BYTES, MAX_PERSON_NAME_CHARS,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_enterprise::application::{
    Answer, ErrorCode, MAX_ADMIN_PEOPLE_PAGE, MAX_ADMIN_PEOPLE_QUERY_BYTES,
};
use nessa_enterprise::domain::{PinnedKeys, ViewApplied};
use nessa_enterprise::domain::{
    Refusal, DIGEST_BYTES, MAX_AUTHORITY_TLS_ROOTS, MAX_ENTERPRISE_ADMINS, MAX_ID_BYTES,
    MAX_KEPT_ROTATIONS, MAX_NAME_CHARS, MAX_NEEDS, MAX_PUBLISHED_PEOPLE, MAX_PUBLISHED_TEAMS,
    MAX_REVISION, MAX_SUBJECT_BYTES, NONCE_BYTES, SIGNATURE_BYTES,
};
use nessa_enterprise::infrastructure::signer::{receive, ROTATION_DOMAIN, VIEW_DOMAIN};
use nessa_enterprise::infrastructure::wire::{
    canonical, decode_invite_token, decode_request, decode_response, encode_invite_token,
    encode_response, rotation_bytes, view_bytes, Response, MAX_INVITE_TOKEN_BYTES,
    MAX_MESSAGE_CHARS, MAX_ORIGIN_BYTES, MAX_PERSON_BINDINGS, MAX_REQUEST_ID_BYTES,
    MAX_SESSION_BYTES,
};
use nessa_secrets::application::SignerPublic;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = include_str!("../../../protocol/enterprise/v1.json");
const VECTORS: &str = include_str!("../../../protocol/enterprise/vectors.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    version: u8,
    wire: Vec<WireCase>,
    signing: Vec<SigningCase>,
    #[serde(rename = "knownAnswer")]
    known_answer: KnownAnswer,
    #[serde(rename = "callerProofs")]
    caller_proofs: Vec<Value>,
    #[serde(rename = "adminIntents")]
    admin_intents: Vec<Value>,
    #[serde(rename = "requestDigests")]
    request_digests: Vec<RequestDigestCase>,
    #[serde(rename = "inviteTokens")]
    invite_tokens: Vec<InviteTokenCase>,
}

#[derive(Deserialize)]
struct InviteTokenCase {
    name: String,
    token: String,
    #[serde(rename = "inviteRef")]
    invite_ref: String,
    fingerprint: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestDigestCase {
    name: String,
    value: Value,
    canonical: String,
    request: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KnownAnswer {
    case: String,
    seed: String,
    domain: String,
    public: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SigningCase {
    name: String,
    value: Value,
    canonical: String,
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
    assert!(!vectors.caller_proofs.is_empty() && !vectors.admin_intents.is_empty());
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
        assert_eq!(
            encode_response(&response).unwrap(),
            case.value,
            "{}",
            case.name
        );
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
    let people: Vec<Value> = (0..=MAX_PUBLISHED_PEOPLE)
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
    let person = person_number;
    let items: Vec<Value> = (0..count)
        .map(|index| match field {
            "teams" => serde_json::json!({"group": format!("g{index}"), "name": "Team"}),
            "needs" => serde_json::json!({"kind": "person", "person": person(index)}),
            _ => Value::String(person(index)),
        })
        .collect();
    request["params"]["publication"][field] = Value::Array(items);
    request["params"]["publication"]["teamMembers"] = Value::Array(Vec::new());
    request
}

#[test]
fn the_decoder_and_the_schema_refuse_one_past_each_publication_bound() {
    let schema = schema();
    let request = validator(&schema, "Request");
    for (field, bound) in [
        ("members", MAX_PUBLISHED_PEOPLE),
        ("needs", MAX_NEEDS),
        ("teams", MAX_PUBLISHED_TEAMS),
    ] {
        assert!(
            request.is_valid(&oversized_publication(field, bound)),
            "{field}: the schema accepts the bound"
        );
        assert!(
            decode_request(&oversized_publication(field, bound).to_string()).is_ok(),
            "{field}: the decoder accepts the bound"
        );
        let value = oversized_publication(field, bound + 1);
        assert!(!request.is_valid(&value), "{field}: the schema refuses");
        assert!(
            decode_request(&value.to_string()).is_err(),
            "{field}: the decoder refuses"
        );
    }
}

fn bounds_in(node: &Value, pointer: &str, found: &mut BTreeMap<String, u64>) {
    match node {
        Value::Object(object) => {
            for (key, child) in object {
                let here = format!("{pointer}/{key}");
                if matches!(key.as_str(), "maxLength" | "maxItems" | "maximum") {
                    found.insert(here.clone(), child.as_u64().unwrap());
                }
                bounds_in(child, &here, found);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                bounds_in(child, &format!("{pointer}/{index}"), found);
            }
        }
        _ => {}
    }
}

fn count(bound: usize) -> u64 {
    u64::try_from(bound).unwrap()
}

#[test]
fn every_schema_bound_is_the_rust_constant_that_owns_it() {
    let mut found = BTreeMap::new();
    bounds_in(&schema(), "", &mut found);
    let owned: BTreeMap<String, u64> = [
        ("/$defs/EnterpriseId/maxLength", count(MAX_ID_BYTES)),
        ("/$defs/InviteId/maxLength", count(MAX_ID_BYTES)),
        (
            "/$defs/OrganizationId/maxLength",
            count(MAX_IDENTIFIER_BYTES),
        ),
        ("/$defs/GroupId/maxLength", count(MAX_IDENTIFIER_BYTES)),
        ("/$defs/PersonName/maxLength", count(MAX_PERSON_NAME_CHARS)),
        ("/$defs/OrgName/maxLength", count(MAX_NAME_CHARS)),
        ("/$defs/EnterpriseName/maxLength", count(MAX_NAME_CHARS)),
        ("/$defs/TeamName/maxLength", count(MAX_GROUP_NAME_CHARS)),
        ("/$defs/Revision/maximum", MAX_REVISION),
        ("/$defs/Counter/maximum", MAX_REVISION),
        ("/$defs/Milliseconds/maximum", MAX_REVISION),
        ("/$defs/Email/maxLength", count(MAX_EMAIL_BYTES)),
        ("/$defs/Origin/maxLength", count(MAX_ORIGIN_BYTES)),
        ("/$defs/Keys/maxItems", count(MAX_ORG_KEYS)),
        (
            "/$defs/Binding/properties/issuer/maxLength",
            count(MAX_SUBJECT_BYTES),
        ),
        (
            "/$defs/Binding/properties/client/maxLength",
            count(MAX_SUBJECT_BYTES),
        ),
        (
            "/$defs/Binding/properties/subject/maxLength",
            count(MAX_SUBJECT_BYTES),
        ),
        (
            "/$defs/IdentitySource/properties/issuer/maxLength",
            count(MAX_SUBJECT_BYTES),
        ),
        (
            "/$defs/IdentitySource/properties/client/maxLength",
            count(MAX_SUBJECT_BYTES),
        ),
        (
            "/$defs/TeamMembers/properties/members/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/OrgPublication/properties/members/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/OrgPublication/properties/admins/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/OrgPublication/properties/teams/maxItems",
            count(MAX_PUBLISHED_TEAMS),
        ),
        (
            "/$defs/OrgPublication/properties/teamMembers/maxItems",
            count(MAX_PUBLISHED_TEAMS),
        ),
        (
            "/$defs/OrgPublication/properties/needs/maxItems",
            count(MAX_NEEDS),
        ),
        (
            "/$defs/Acceptance/properties/people/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/AdminChange/oneOf/5/properties/admins/maxItems",
            count(MAX_ENTERPRISE_ADMINS),
        ),
        ("/$defs/RequestId/maxLength", count(MAX_REQUEST_ID_BYTES)),
        (
            "/$defs/InviteToken/maxLength",
            count(MAX_INVITE_TOKEN_BYTES),
        ),
        (
            "/$defs/FrameProof/properties/statement/maxLength",
            count(MAX_STATEMENT_BYTES),
        ),
        (
            "/$defs/Request/oneOf/7/properties/params/properties/session/maxLength",
            count(MAX_SESSION_BYTES),
        ),
        (
            "/$defs/Person/properties/bindings/maxItems",
            count(MAX_PERSON_BINDINGS),
        ),
        (
            "/$defs/ViewTeamMembers/properties/members/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/EnterpriseView/properties/admins/maxItems",
            count(MAX_PUBLISHED_PEOPLE),
        ),
        (
            "/$defs/EnterpriseView/properties/authorityTlsRoots/maxItems",
            count(MAX_AUTHORITY_TLS_ROOTS),
        ),
        (
            "/$defs/Response/oneOf/1/properties/error/properties/message/maxLength",
            count(MAX_MESSAGE_CHARS),
        ),
        (
            "/$defs/Result/oneOf/0/properties/rotations/maxItems",
            count(MAX_KEPT_ROTATIONS),
        ),
        (
            "/$defs/Request/oneOf/8/properties/params/properties/query/maxLength",
            count(MAX_ADMIN_PEOPLE_QUERY_BYTES),
        ),
        (
            "/$defs/Result/oneOf/6/properties/people/maxItems",
            count(MAX_ADMIN_PEOPLE_PAGE),
        ),
    ]
    .into_iter()
    .map(|(pointer, bound)| (pointer.to_owned(), bound))
    .collect();
    assert_eq!(found, owned);
}

#[test]
fn a_frame_naming_a_key_twice_is_refused_at_any_depth() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let policy = vectors
        .wire
        .into_iter()
        .find(|case| case.name == "admin sets the default rule")
        .unwrap()
        .value;
    let frame = policy.to_string();
    assert!(decode_request(&frame).is_ok());
    let sharing = policy["params"]["change"]["policy"]["sharingIn"]
        .as_str()
        .unwrap();
    let marker = format!("\"sharingIn\":\"{sharing}\"");
    assert_eq!(frame.matches(&marker).count(), 1);
    for (first, second) in [("on", "off"), ("off", "on"), ("on", "on"), ("off", "off")] {
        let doubled = frame.replacen(
            &marker,
            &format!("\"sharingIn\":\"{first}\",\"sharingIn\":\"{second}\""),
            1,
        );
        assert!(decode_request(&doubled).is_err(), "{doubled}");
    }
    let top = frame.replacen("{\"id\":", "{\"id\":\"0\",\"id\":", 1);
    assert_ne!(top, frame);
    assert!(decode_request(&top).is_err(), "{top}");
    let committed = "{\"id\":\"1\",\"result\":{\"kind\":\"committed\",\"revision\":2}}";
    assert!(decode_response(committed).is_ok());
    for doubled in [
        "{\"id\":\"1\",\"result\":{\"kind\":\"committed\",\"revision\":2,\"revision\":3}}",
        "{\"id\":\"1\",\"result\":{\"kind\":\"committed\",\"revision\":2,\"revision\":2}}",
        "{\"id\":\"1\",\"id\":\"1\",\"result\":{\"kind\":\"committed\",\"revision\":2}}",
    ] {
        assert!(decode_response(doubled).is_err(), "{doubled}");
    }
}

#[test]
fn the_decoder_refuses_a_list_where_the_schema_wants_an_object() {
    assert!(decode_request(
        r#"{"id":"1","method":"enterprise.leave","params":{"organization":"o1"},"proof":{"statement":"e30.c2ln","nonce":"AwMDAwMDAwMDAwMDAwMDAw"}}"#
    )
    .is_ok());
    assert!(decode_request(r#"{"id":"1","method":"enterprise.leave","params":["o1"],"proof":{"statement":"e30.c2ln","nonce":"AwMDAwMDAwMDAwMDAwMDAw"}}"#).is_err());
    assert!(decode_response(r#"{"id":"1","error":{"code":"conflict","message":""}}"#).is_ok());
    assert!(decode_response(r#"{"id":"1","error":["conflict",""]}"#).is_err());
}

#[test]
fn a_response_the_reader_would_refuse_is_never_encoded() {
    let fits = Response {
        id: "1".to_owned(),
        answer: Answer::Error {
            code: ErrorCode::Conflict,
            message: "x".repeat(MAX_MESSAGE_CHARS),
        },
    };
    assert!(encode_response(&fits).is_ok());
    let long = Response {
        id: "1".to_owned(),
        answer: Answer::Error {
            code: ErrorCode::Conflict,
            message: "x".repeat(MAX_MESSAGE_CHARS + 1),
        },
    };
    assert!(encode_response(&long).is_err());
    let unnamed = Response {
        id: String::new(),
        answer: Answer::Unchanged,
    };
    assert!(encode_response(&unnamed).is_err());
}

#[test]
fn signed_bytes_are_the_canonical_bytes_the_vectors_name() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    assert!(!vectors.signing.is_empty());
    for case in &vectors.signing {
        assert_eq!(
            String::from_utf8(canonical(&case.value)).unwrap(),
            case.canonical,
            "{}",
            case.name
        );
    }
    let view_case = vectors
        .signing
        .iter()
        .find(|case| case.name == "a view")
        .unwrap();
    let signed = vectors
        .wire
        .iter()
        .find(|case| case.name == "a signed view")
        .unwrap();
    let Answer::View(signed_view) = decode_response(&signed.value.to_string()).unwrap().answer
    else {
        panic!("a view answer");
    };
    assert_eq!(signed.value["result"]["view"], view_case.value);
    assert_eq!(
        String::from_utf8(view_bytes(&signed_view.view)).unwrap(),
        view_case.canonical
    );
    let rotation_case = vectors
        .signing
        .iter()
        .find(|case| case.name == "a rotation")
        .unwrap();
    let key = |field: &str| {
        let text = rotation_case.value[field].as_str().unwrap();
        let bytes: [u8; 32] = URL_SAFE_NO_PAD.decode(text).unwrap().try_into().unwrap();
        DeviceKey::new(bytes)
    };
    assert_eq!(
        String::from_utf8(rotation_bytes(&key("from"), &key("to"))).unwrap(),
        rotation_case.canonical
    );
}

#[test]
fn the_schema_sizes_keys_and_signatures_by_their_rust_lengths() {
    let schema = schema();
    let pattern = |def: &str, bytes: usize| {
        assert_eq!(
            schema["$defs"][def]["pattern"],
            format!(
                "^[A-Za-z0-9_-]{{{}}}$",
                URL_SAFE_NO_PAD.encode(vec![0u8; bytes]).len()
            )
        );
    };
    pattern("Signature", SIGNATURE_BYTES);
    pattern("DeviceKey", DeviceKey::LENGTH);
    pattern("Nonce", NONCE_BYTES);
    pattern("Digest", DIGEST_BYTES);
}

#[test]
fn a_known_ed25519_signature_over_the_rich_view_checks_and_decodes() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let known = &vectors.known_answer;
    assert_eq!(known.domain.as_bytes(), VIEW_DOMAIN.as_bytes());
    assert_eq!(known.seed.len(), 64);
    let case = vectors
        .signing
        .iter()
        .find(|case| case.name == known.case)
        .unwrap();
    let wire = vectors
        .wire
        .iter()
        .find(|case| case.name == "a signed rich view")
        .unwrap();
    let Answer::View(signed) = decode_response(&wire.value.to_string()).unwrap().answer else {
        panic!("a view answer");
    };
    assert_eq!(wire.value["result"]["view"], case.value);
    assert_eq!(
        String::from_utf8(view_bytes(&signed.view)).unwrap(),
        case.canonical
    );
    let public = SignerPublic::from_bytes(&URL_SAFE_NO_PAD.decode(&known.public).unwrap()).unwrap();
    let signature = URL_SAFE_NO_PAD.decode(&known.signature).unwrap();
    assert_eq!(signature, signed.signature);
    assert!(public.verify(VIEW_DOMAIN, case.canonical.as_bytes(), &signature));
    assert!(public.verify(VIEW_DOMAIN, &view_bytes(&signed.view), &signed.signature));
    assert!(!public.verify(ROTATION_DOMAIN, case.canonical.as_bytes(), &signature));
    let key = DeviceKey::new(public.bytes().try_into().unwrap());
    let pinned = PinnedKeys::new(
        signed.view.enterprise().clone(),
        signed.view.organization().clone(),
        [key],
    );
    assert!(matches!(
        receive(None, &signed, &pinned).view,
        ViewApplied::Applied(_)
    ));
}

#[test]
fn a_signed_view_decodes_only_to_the_bytes_that_were_signed() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let wire = vectors
        .wire
        .iter()
        .find(|case| case.name == "a signed rich view")
        .unwrap();
    assert!(decode_response(&wire.value.to_string()).is_ok());
    let mut reordered = 0;
    for list in [
        "orgs",
        "people",
        "memberships",
        "teams",
        "teamMembers",
        "offers",
    ] {
        let mut sent = wire.value.clone();
        let Some(items) = sent["result"]["view"][list].as_array_mut() else {
            continue;
        };
        if items.len() < 2 {
            continue;
        }
        items.reverse();
        match decode_response(&sent.to_string()) {
            Ok(Response {
                answer: Answer::View(signed),
                ..
            }) => assert_eq!(
                view_bytes(&signed.view),
                canonical(&sent["result"]["view"]),
                "{list} reversed decodes to other bytes than were signed"
            ),
            Ok(_) => panic!("a view answer"),
            Err(_) => reordered += 1,
        }
    }
    assert!(reordered > 0);
}

#[test]
fn spec_entorg_022_a_request_digest_is_its_frame_without_the_proof() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    assert!(vectors.request_digests.len() >= 3);
    let mut seen = BTreeSet::new();
    for case in &vectors.request_digests {
        assert_eq!(
            String::from_utf8(canonical(&case.value)).unwrap(),
            case.canonical,
            "{}",
            case.name
        );
        let mut framed = case.value.clone();
        framed["proof"] =
            serde_json::json!({"statement": "e30.c2ln", "nonce": "AwMDAwMDAwMDAwMDAwMDAw"});
        let request = decode_request(&framed.to_string()).unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(request.frame.request),
            case.request,
            "{}",
            case.name
        );
        assert!(seen.insert(case.request.clone()), "{}", case.name);
    }
}

#[test]
fn invite_tokens_round_trip_and_match_the_shared_vectors() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    assert!(vectors.invite_tokens.len() >= 4);
    let mut fingerprints = BTreeSet::new();
    for case in &vectors.invite_tokens {
        let decoded = decode_invite_token(&case.token).expect(&case.name);
        assert_eq!(
            encode_invite_token(&decoded).unwrap(),
            case.token,
            "{}",
            case.name
        );
        assert_eq!(
            decoded.invite_ref().as_str(),
            case.invite_ref,
            "{}",
            case.name
        );
        assert_eq!(
            decoded.fingerprint().as_str(),
            case.fingerprint,
            "{}",
            case.name
        );
        fingerprints.insert(case.fingerprint.clone());
    }
    assert_eq!(fingerprints.len(), vectors.invite_tokens.len());
}

#[test]
fn encode_request_round_trips_every_valid_wire_request() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let mut tested = 0usize;
    for case in &vectors.wire {
        if case.def != "Request" || !case.decoder {
            continue;
        }
        let decoded = decode_request(&case.value.to_string()).expect(&case.name);
        let encoded = nessa_enterprise::infrastructure::wire::encode_request(
            &decoded.id,
            &decoded.frame.call,
            &decoded.frame.proof,
        )
        .expect(&case.name);
        let reparsed = decode_request(&encoded.to_string()).expect(&case.name);
        assert_eq!(reparsed.id, decoded.id, "{}", case.name);
        assert_eq!(reparsed.frame.call, decoded.frame.call, "{}", case.name);
        assert_eq!(reparsed.frame.proof, decoded.frame.proof, "{}", case.name);
        let expected_digest = nessa_enterprise::infrastructure::caller_proof::request_digest(
            &nessa_enterprise::infrastructure::wire::unproven_request(
                &decoded.id,
                &decoded.frame.call,
            ),
        );
        assert_eq!(reparsed.frame.request, expected_digest, "{}", case.name);
        tested += 1;
    }
    assert!(tested >= 8);
}

#[test]
fn spec_awsdep_025_an_enterprise_takes_the_longest_sign_in_an_aws_setup_takes() {
    let spelled: serde_json::Value = serde_json::from_str(include_str!(
        "../../../protocol/defaults/company-sign-in.json"
    ))
    .unwrap();
    let longest = |name: &str| spelled[name]["maxLength"].as_u64().unwrap() as usize;
    let issuer = format!("{:a<1$}", "https://", longest("issuer"));
    assert!(nessa_enterprise::domain::Issuer::new(issuer).is_ok());
    let client = "a".repeat(longest("clientId"));
    assert!(nessa_enterprise::domain::ClientId::new(client).is_ok());
}
