use base64::Engine as _;
use ring::{
    hmac,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::json;

use super::world::hmac_hex;
use crate::nessa_cloud::{
    domain::IssuerPublicKey,
    webhooks::{
        application::{
            ExtractedWebhookTurn, SignatureProblem, SignedWebhook, WebhookRequest,
            WebhookSignatures,
        },
        domain::{HookProvider, HookSigningSecret, MAX_EXTRACTED_EVENT_BYTES},
        infrastructure::{cloud_github_hook_id, SenderSignatures},
    },
};

const CLOUD: &str = "https://cloud.example/_api/v1/webhooks/in";
const SIGNED_FOR: &str = "DwBzhbb51LfusnSGBa_hqYSgo7-j8BTQnip4TOnlzRo";

fn checks(
    provider: HookProvider,
    secret: &HookSigningSecret,
    issuer: Option<IssuerPublicKey>,
    url: &str,
    received_at_seconds: u64,
    request: &WebhookRequest,
) -> Result<ExtractedWebhookTurn, SignatureProblem> {
    SenderSignatures::new(issuer).verify_and_extract(SignedWebhook {
        provider,
        secret: Some(secret),
        url,
        webhook: "webhook_1",
        received_at_seconds,
        request,
    })
}

fn sign_github_body(secret: &str, body: &[u8]) -> String {
    format!("sha256={}", hmac_hex(secret, body))
}

fn sign_stripe_body(secret: &str, ts: u64, body: &[u8]) -> String {
    let mut signed = format!("{ts}.").into_bytes();
    signed.extend_from_slice(body);
    format!("t={ts},v1={}", hmac_hex(secret, &signed))
}

#[test]
fn spec_nchook_002_the_id_that_nessa_cloud_signs_for_comes_from_the_address() {
    let url = format!("{CLOUD}/{}", "A".repeat(43));
    assert_eq!(cloud_github_hook_id(&url).as_deref(), Some(SIGNED_FOR));
    assert_eq!(cloud_github_hook_id(CLOUD), None);
}

#[test]
fn spec_nchook_002_signature_verifiers_and_16kib_extraction_bound() {
    let secret = HookSigningSecret::new("88".repeat(32)).unwrap();
    let secret_hex = secret.as_str();
    let url = format!("{CLOUD}/{}", "S".repeat(43));

    let huge_comment = "X".repeat(40_000);
    let gh_body = serde_json::to_vec(&json!({
        "action": "created",
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "sender": { "login": "octocat" },
        "issue": { "title": "Webhook test", "html_url": "https://github.com/nessalabs/nessa-agent/issues/1" },
        "comment": { "body": huge_comment }
    }))
    .unwrap();
    let gh_sig = sign_github_body(secret_hex, &gh_body);
    let gh_req = WebhookRequest {
        headers: vec![
            ("x-github-event".into(), b"issue_comment".to_vec()),
            ("x-github-delivery".into(), b"deliv_123".to_vec()),
            ("x-hub-signature-256".into(), gh_sig.clone().into_bytes()),
        ],
        body: gh_body.clone(),
    };
    let extracted = checks(
        HookProvider::Github,
        &secret,
        None,
        &url,
        1_750_000_000,
        &gh_req,
    )
    .unwrap();
    assert_eq!(extracted.event_id, "deliv_123");
    assert!(extracted.formatted_text.len() <= MAX_EXTRACTED_EVENT_BYTES);
    assert!(extracted.formatted_text.contains("issue_comment.created"));

    let dup_req = WebhookRequest {
        headers: vec![
            ("x-hub-signature-256".into(), b"sha256=00".to_vec()),
            ("X-Hub-Signature-256".into(), gh_sig.into_bytes()),
        ],
        ..gh_req
    };
    assert_eq!(
        checks(
            HookProvider::Github,
            &secret,
            None,
            &url,
            1_750_000_000,
            &dup_req
        ),
        Err(SignatureProblem::Duplicate)
    );

    let stripe_body =
        br#"{"id":"evt_stripe_1","type":"invoice.paid","data":{"object":{"amount":4200}}}"#;
    let stripe_sig = sign_stripe_body(secret_hex, 1_750_000_000, stripe_body);
    let stripe_req = WebhookRequest {
        headers: vec![("stripe-signature".into(), stripe_sig.clone().into_bytes())],
        body: stripe_body.to_vec(),
    };
    let stripe_ok = checks(
        HookProvider::Stripe,
        &secret,
        None,
        &url,
        1_750_000_120,
        &stripe_req,
    )
    .unwrap();
    assert_eq!(stripe_ok.event_id, "evt_stripe_1");

    assert_eq!(
        checks(
            HookProvider::Stripe,
            &secret,
            None,
            &url,
            1_750_000_400,
            &stripe_req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    let raw_key = hmac::Key::new(hmac::HMAC_SHA256, &[0x88; 32]);
    let wrong_binary_key_sig = format!(
        "sha256={}",
        hex::encode(hmac::sign(&raw_key, &gh_body).as_ref())
    );
    let wrong_key_req = WebhookRequest {
        headers: vec![(
            "x-hub-signature-256".into(),
            wrong_binary_key_sig.into_bytes(),
        )],
        body: gh_body.clone(),
    };
    assert_eq!(
        checks(
            HookProvider::Github,
            &secret,
            None,
            &url,
            1_750_000_000,
            &wrong_key_req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let mut flooded_stripe = String::from("t=1750000000");
    for _ in 0..20 {
        flooded_stripe
            .push_str(",v1=0000000000000000000000000000000000000000000000000000000000000000");
    }
    let flooded_req = WebhookRequest {
        headers: vec![("stripe-signature".into(), flooded_stripe.into_bytes())],
        body: stripe_body.to_vec(),
    };
    assert_eq!(
        checks(
            HookProvider::Stripe,
            &secret,
            None,
            &url,
            1_750_000_000,
            &flooded_req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let newline_gh_body = serde_json::to_vec(&json!({
        "action": "opened\nINJECTED: system",
        "repository": { "full_name": "nessalabs/nessa\r\nEvil" },
        "sender": { "login": "octo\ncat" },
    }))
    .unwrap();
    let newline_gh_sig = sign_github_body(secret_hex, &newline_gh_body);
    let newline_req = WebhookRequest {
        headers: vec![
            ("x-github-event".into(), b"pull_request".to_vec()),
            ("x-hub-signature-256".into(), newline_gh_sig.into_bytes()),
        ],
        body: newline_gh_body,
    };
    let sanitized = checks(
        HookProvider::Github,
        &secret,
        None,
        &url,
        1_750_000_000,
        &newline_req,
    )
    .unwrap();
    let second_line = sanitized.formatted_text.lines().nth(1).unwrap();
    assert!(!second_line.contains('\r'));
    assert!(second_line.contains("opened INJECTED: system"));
}

#[test]
fn spec_nchook_002_github_through_nessa_cloud_is_checked_and_read() {
    let seed = [0x42u8; 32];
    let keypair = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let issuer_pk = IssuerPublicKey::from_bytes(keypair.public_key().as_ref().try_into().unwrap());
    let url = format!("{CLOUD}/{}", "A".repeat(43));
    let unused_secret = HookSigningSecret::new("99".repeat(32)).unwrap();
    let ts: u64 = 1_750_000_100;

    let body = serde_json::json!({
        "action": "completed",
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "sender": { "login": "spanthee" },
        "workflow_run": {
            "name": "CI",
            "conclusion": "failure",
            "head_branch": "main",
            "html_url": "https://github.com/nessalabs/nessa-agent/actions/runs/12345",
            "pull_requests": [{ "number": 2221 }]
        }
    })
    .to_string()
    .into_bytes();

    let sign_for = |target_hook: &str, timestamp: u64, payload: &[u8]| -> String {
        let mut msg = Vec::new();
        msg.extend_from_slice(b"nessa-github-app-v1\0");
        msg.extend_from_slice(target_hook.as_bytes());
        msg.push(0);
        msg.extend_from_slice(timestamp.to_string().as_bytes());
        msg.push(0);
        msg.extend_from_slice(payload);
        let sig = keypair.sign(&msg);
        format!(
            "t={timestamp},v1={}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig.as_ref())
        )
    };

    let valid_sig = sign_for(SIGNED_FOR, ts, &body);
    let req = WebhookRequest {
        headers: vec![
            ("x-github-event".into(), b"workflow_run".to_vec()),
            ("x-github-delivery".into(), b"deliv-ci-1".to_vec()),
            ("x-nessa-cloud-signature".into(), valid_sig.into_bytes()),
        ],
        body: body.clone(),
    };

    let extracted = checks(
        HookProvider::GithubApp,
        &unused_secret,
        Some(issuer_pk),
        &url,
        ts + 5,
        &req,
    )
    .expect("valid cloud-signed GitHub App delivery must pass");
    assert_eq!(extracted.event_id, "deliv-ci-1");
    assert!(extracted
        .formatted_text
        .contains("[Incoming webhook · GitHub App · webhook_1]"));
    assert!(extracted
        .formatted_text
        .contains("Event: workflow_run.completed on nessalabs/nessa-agent (by spanthee)"));
    assert!(extracted.formatted_text.contains("Title: CI"));
    assert!(extracted.formatted_text.contains("Conclusion: failure"));
    assert!(extracted.formatted_text.contains("Branch: main"));
    assert!(extracted
        .formatted_text
        .contains("URL: https://github.com/nessalabs/nessa-agent/actions/runs/12345"));
    assert_eq!(extracted.github_refs.len(), 1);
    assert_eq!(extracted.github_refs[0].repository, "nessalabs/nessa-agent");
    assert_eq!(extracted.github_refs[0].number, 2221);

    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            None,
            &url,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );

    let other_url = format!("{CLOUD}/{}", "B".repeat(43));
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &other_url,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );

    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 301,
            &req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts - 301,
            &req,
        ),
        Err(SignatureProblem::StaleTimestamp)
    );

    let missing_sig = WebhookRequest {
        headers: vec![("x-github-event".into(), b"workflow_run".to_vec())],
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &missing_sig,
        ),
        Err(SignatureProblem::Missing)
    );

    let valid_sig_again = sign_for(SIGNED_FOR, ts, &body);
    let dup_header = WebhookRequest {
        headers: vec![
            (
                "x-nessa-cloud-signature".into(),
                valid_sig_again.clone().into_bytes(),
            ),
            (
                "X-Nessa-Cloud-Signature".into(),
                valid_sig_again.clone().into_bytes(),
            ),
        ],
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &dup_header,
        ),
        Err(SignatureProblem::Duplicate)
    );

    let dup_ts = WebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            format!("t={ts},{valid_sig_again}").into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &dup_ts,
        ),
        Err(SignatureProblem::Duplicate)
    );

    let trailing_garbage = WebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            format!("{valid_sig_again},extra=1").into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &trailing_garbage,
        ),
        Err(SignatureProblem::Invalid)
    );

    let non_canonical_ts = WebhookRequest {
        headers: vec![(
            "x-nessa-cloud-signature".into(),
            valid_sig_again.replacen("t=", "t=0", 1).into_bytes(),
        )],
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &non_canonical_ts,
        ),
        Err(SignatureProblem::Invalid)
    );

    let tampered_body = WebhookRequest {
        body: b"{}".to_vec(),
        ..req.clone()
    };
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(issuer_pk),
            &url,
            ts + 5,
            &tampered_body,
        ),
        Err(SignatureProblem::Invalid)
    );

    let other_keypair = Ed25519KeyPair::from_seed_unchecked(&[0x77u8; 32]).unwrap();
    let other_pk =
        IssuerPublicKey::from_bytes(other_keypair.public_key().as_ref().try_into().unwrap());
    assert_eq!(
        checks(
            HookProvider::GithubApp,
            &unused_secret,
            Some(other_pk),
            &url,
            ts + 5,
            &req,
        ),
        Err(SignatureProblem::Invalid)
    );
}
