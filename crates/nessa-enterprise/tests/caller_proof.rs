use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::application::{AdminChange, Call};
use nessa_enterprise::domain::{
    CallerProof, Digest, EnterpriseId, Milliseconds, Nonce, Observed, Revision,
};
use nessa_enterprise::infrastructure::caller_proof::{
    admin_intent, admin_intent_bytes, caller_proof_bytes, claim, CALLER_TAG,
};
use nessa_enterprise::infrastructure::wire::{admin_change_value, decode_request};
use nessa_types::http_origin::HttpOrigin;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

const VECTORS: &str = include_str!("../../../protocol/enterprise/vectors.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vectors {
    caller_proofs: Vec<ProofCase>,
    admin_intents: Vec<IntentCase>,
}

#[derive(Deserialize)]
struct ProofCase {
    name: String,
    value: Claim,
    canonical: String,
    claim: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Claim {
    tag: String,
    channel: String,
    audience: String,
    organization: String,
    request: String,
    issued_at_ms: u64,
    nonce: String,
    intent: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IntentCase {
    name: String,
    enterprise: String,
    audience: String,
    change: Value,
    expected_revision: u64,
    canonical: String,
    intent: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(VECTORS).unwrap()
}

fn bytes<const N: usize>(text: &str) -> [u8; N] {
    URL_SAFE_NO_PAD.decode(text).unwrap().try_into().unwrap()
}

fn origin(text: &str) -> HttpOrigin {
    HttpOrigin::parse(text).unwrap()
}

fn proof(claim: &Claim) -> CallerProof {
    assert_eq!(claim.tag, CALLER_TAG);
    CallerProof::expected(
        Observed {
            channel: bytes(&claim.channel),
            audience: origin(&claim.audience),
            request: bytes(&claim.request),
            intent: claim.intent.as_deref().map(bytes),
        },
        OrganizationId::new(claim.organization.clone()).unwrap(),
        Milliseconds::new(claim.issued_at_ms).unwrap(),
        bytes::<16>(&claim.nonce),
    )
}

#[test]
fn spec_entorg_027_claim_bytes_match_the_shared_vectors() {
    let cases = vectors().caller_proofs;
    assert!(cases.len() >= 9);
    for case in &cases {
        let proof = proof(&case.value);
        assert_eq!(
            String::from_utf8(caller_proof_bytes(&proof)).unwrap(),
            case.canonical,
            "{}",
            case.name
        );
        assert_eq!(claim(&proof), bytes::<32>(&case.claim), "{}", case.name);
    }
}

#[test]
fn spec_entorg_027_each_field_changed_alone_changes_the_claim() {
    let cases = vectors().caller_proofs;
    let claims: BTreeSet<Digest> = cases
        .iter()
        .map(|case| claim(&proof(&case.value)))
        .collect();
    assert_eq!(claims.len(), cases.len());
    let base = proof(&cases[0].value);
    let mut seen = BTreeSet::new();
    let channel: Digest = [9; 32];
    let request: Digest = [10; 32];
    let nonce: Nonce = [11; 16];
    let organization = OrganizationId::new("o9").unwrap();
    let observed = |channel, audience: HttpOrigin, request, intent| Observed {
        channel,
        audience,
        request,
        intent,
    };
    let variants = [
        base.clone(),
        CallerProof::expected(
            observed(
                channel,
                base.audience().clone(),
                *base.request(),
                base.intent().copied(),
            ),
            base.organization().clone(),
            base.issued_at_ms(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                origin("https://elsewhere.example"),
                *base.request(),
                base.intent().copied(),
            ),
            base.organization().clone(),
            base.issued_at_ms(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                base.audience().clone(),
                request,
                base.intent().copied(),
            ),
            base.organization().clone(),
            base.issued_at_ms(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                base.audience().clone(),
                *base.request(),
                None,
            ),
            base.organization().clone(),
            base.issued_at_ms(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                base.audience().clone(),
                *base.request(),
                base.intent().copied(),
            ),
            organization,
            base.issued_at_ms(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                base.audience().clone(),
                *base.request(),
                base.intent().copied(),
            ),
            base.organization().clone(),
            Milliseconds::new(base.issued_at_ms().get() + 1).unwrap(),
            *base.nonce(),
        ),
        CallerProof::expected(
            observed(
                *base.channel(),
                base.audience().clone(),
                *base.request(),
                base.intent().copied(),
            ),
            base.organization().clone(),
            base.issued_at_ms(),
            nonce,
        ),
    ];
    for variant in &variants {
        assert!(seen.insert(claim(variant)));
    }
}

#[test]
fn spec_entorg_027_admin_intent_matches_the_shared_vectors() {
    let cases = vectors().admin_intents;
    assert!(cases.len() >= 5);
    let mut intents = BTreeSet::new();
    for case in &cases {
        let change = admin_change(&case.change, case.expected_revision);
        assert_eq!(admin_change_value(&change), case.change, "{}", case.name);
        let enterprise = EnterpriseId::new(case.enterprise.clone()).unwrap();
        let audience = origin(&case.audience);
        let revision = Revision::new(case.expected_revision).unwrap();
        let mut expected = case.canonical.clone().into_bytes();
        expected.extend_from_slice(&case.expected_revision.to_be_bytes());
        assert_eq!(
            admin_intent_bytes(&enterprise, &audience, &change, revision),
            expected,
            "{}",
            case.name
        );
        let intent = admin_intent(&enterprise, &audience, &change, revision);
        assert_eq!(intent, bytes::<32>(&case.intent), "{}", case.name);
        assert!(intents.insert(intent), "{}", case.name);
    }
}

#[test]
fn spec_entorg_027_every_admin_change_encodes_as_it_decodes() {
    let wire: WireVectors = serde_json::from_str(VECTORS).unwrap();
    let mut kinds = BTreeSet::new();
    for case in wire.wire.iter().filter(|case| case.decoder) {
        if case.value.get("method").and_then(Value::as_str) != Some("enterprise.admin") {
            continue;
        }
        let change = &case.value["params"]["change"];
        let revision = case.value["params"]["expectedRevision"].as_u64().unwrap();
        let decoded = admin_change(change, revision);
        assert_eq!(&admin_change_value(&decoded), change, "{}", case.name);
        kinds.insert(change["kind"].as_str().unwrap().to_owned());
    }
    assert_eq!(kinds.len(), 11, "{kinds:?}");
}

#[derive(Deserialize)]
struct WireVectors {
    wire: Vec<WireCase>,
}

#[derive(Deserialize)]
struct WireCase {
    name: String,
    value: Value,
    decoder: bool,
}

fn admin_change(change: &Value, expected_revision: u64) -> AdminChange {
    let frame = serde_json::json!({
        "id": "1",
        "method": "enterprise.admin",
        "params": {"session": "s", "expectedRevision": expected_revision, "change": change},
        "proof": {"statement": "e30.c2ln", "nonce": "AwMDAwMDAwMDAwMDAwMDAw"},
    });
    match decode_request(&frame.to_string()).unwrap().frame.call {
        Call::Admin { change, .. } => change,
        other => panic!("not an admin call: {other:?}"),
    }
}
