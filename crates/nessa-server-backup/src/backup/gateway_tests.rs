use super::content_is_secret;

#[test]
fn detects_tokens_keys_cookies_credentials_passwords_and_verifiers() {
    let secrets = [
        br#"{"access_token":"abc"}"#.as_slice(),
        br#"{"refreshToken":"def"}"#,
        br#"{"apiKey":"xyz"}"#,
        br#"{"client_secret":"s3cr3t"}"#,
        br#"{"password":"hunter2"}"#,
        br#"{"cookie":"session=123"}"#,
        br#"{"credentials":{"a":1}}"#,
        br#"{"verifier":"pkce"}"#,
        br#"{"privateKey":"raw"}"#,
        br#"{"header":"Bearer eyJhbGciOi..."}"#,
        br#"{"ok":true}
{"oauth_token":"leaked"}"#,
        b"-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\n",
    ];
    for sample in secrets {
        assert!(
            content_is_secret(sample),
            "expected secret for {}",
            String::from_utf8_lossy(sample)
        );
    }
}

#[test]
fn allows_benign_public_fields_including_token_counts_and_public_keys() {
    let public = [
        br#"{"id":"conv-1","publicKey":"ed25519:abc","keyId":"k1"}"#.as_slice(),
        br#"{"inputTokens":120,"outputTokens":45,"totalTokens":165,"maxTokens":4096}"#,
        br#"{"idempotencyKey":"req-99","status":"ok"}"#,
    ];
    for sample in public {
        assert!(
            !content_is_secret(sample),
            "unexpected secret classification for {}",
            String::from_utf8_lossy(sample)
        );
    }
}

#[test]
fn unicode_values_do_not_panic_in_secret_detection() {
    assert!(!content_is_secret("{\"msg\":\"hello 😊\"}".as_bytes()));
    assert!(!content_is_secret("{\"msg\":\"🎉🎉🎉\"}".as_bytes()));
    assert!(content_is_secret(
        "{\"auth\":\"Bearer 🎉token\"}".as_bytes()
    ));
}
