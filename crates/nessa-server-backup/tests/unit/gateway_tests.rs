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

#[test]
fn allows_peer_record_credential_ids_null_fields_and_cache_token_counters() {
    let public = [
        br#"{"peerId":"peer-1","credentialId":"cred-1","credentialKind":"peer","purposeCredential":"pairing","receiverCredential":"recv-1","agentCredential":"agent-1","secretName":"my-secret","secretId":"sec-1","tokenId":"tok-1"}"#.as_slice(),
        br#"{"credential":{"credentialId":"cred-1","receiverId":"recv-1"},"token":null}"#,
        br#"{"usage":{"cacheReadInputTokens":1200,"cacheCreationInputTokens":300,"promptTokens":500}}"#,
        br#"{"text":"example \"password\": not_a_key"}"#,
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
fn detects_non_json_env_secret_values_and_escaped_quotes() {
    let secrets = [
        b"GITHUB_VAL=ghp_1234567890abcdef\n".as_slice(),
        b"PAT=\"github_pat_abcdef123456\"\n",
        b"OPENAI=\"sk-proj-secret123\"\n",
        b"AUTH_HEADER=Bearer eyJhbGciOi\n",
        b"AWS_ID=AKIAIOSFODNN7EXAMPLE\n",
        br#"prefix "escaped \"quote\"" "password": "secret""#,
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
fn detects_embedded_json_secrets_in_real_sqlite_file() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("records.sqlite3");
    let conn = nessa_data::local::rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "CREATE TABLE records (id INTEGER PRIMARY KEY, payload TEXT NOT NULL)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO records (payload) VALUES (?1)",
        [r#"{"publicKey":"ed25519:abc","inputTokens":42}"#],
    )
    .unwrap();
    drop(conn);

    let clean_bytes = std::fs::read(&db_path).unwrap();
    assert!(std::str::from_utf8(&clean_bytes).is_err());
    assert!(!content_is_secret(&clean_bytes));

    let conn = nessa_data::local::rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "INSERT INTO records (payload) VALUES (?1)",
        [r#"{"privateKey":"raw"}"#],
    )
    .unwrap();
    drop(conn);

    let secret_bytes = std::fs::read(&db_path).unwrap();
    assert!(std::str::from_utf8(&secret_bytes).is_err());
    assert!(content_is_secret(&secret_bytes));
}
