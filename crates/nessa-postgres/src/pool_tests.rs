use super::*;
use sha2::{Digest, Sha256, Sha384, Sha512};

#[test]
fn default_pool_prefers_tls_and_require_mode_rejects_sslmode_disable() {
    let options = PoolOptions::default();
    assert_eq!(options.tls, TlsMode::Prefer);
    assert!(options.acquire_timeout > Duration::ZERO);

    let default_pool = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db",
        PoolOptions::default(),
    )
    .expect("default prefer pool should construct");
    assert_eq!(default_pool.inner.config.get_ssl_mode(), SslMode::Prefer);
    assert!(default_pool.inner.tls.is_some());
    assert!(!default_pool.inner.tls.as_ref().unwrap().verifies_cert());

    let url_disable = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
        PoolOptions::default(),
    )
    .expect("sslmode=disable should construct under TlsMode::Prefer");
    assert_eq!(url_disable.inner.config.get_ssl_mode(), SslMode::Disable);
    assert!(url_disable.inner.tls.is_none());

    let err = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
        PoolOptions {
            tls: TlsMode::Require,
            ..PoolOptions::default()
        },
    )
    .err()
    .expect("sslmode=disable must be rejected when TlsMode::Require is active");
    assert!(matches!(err, PostgresError::Invalid(_)));

    let tls_pool = Pool::new(
        "postgres://user:pass@db.example.com:5432/db",
        PoolOptions {
            tls: TlsMode::Require,
            ..PoolOptions::default()
        },
    )
    .expect("explicit TlsMode::Require pool should construct");
    assert_eq!(tls_pool.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(tls_pool.inner.tls.as_ref().unwrap().verifies_cert());

    let local_pool = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
        PoolOptions {
            tls: TlsMode::Disable,
            ..PoolOptions::default()
        },
    )
    .expect("explicit TlsMode::Disable should allow local plaintext");
    assert!(local_pool.inner.tls.is_none());
}

#[test]
fn invalid_root_ca_pem_is_rejected() {
    let err = Pool::new(
        "postgres://user:pass@db.example.com:5432/db",
        PoolOptions {
            root_ca_pem: Some(b"not a pem certificate".to_vec()),
            ..PoolOptions::default()
        },
    )
    .err()
    .expect("empty/invalid PEM must be rejected");
    assert!(matches!(err, PostgresError::Invalid(_)));
}

#[tokio::test]
async fn acquire_permit_times_out_when_pool_is_exhausted() {
    let pool = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db",
        PoolOptions {
            size: 1,
            acquire_timeout: Duration::from_millis(25),
            tls: TlsMode::Disable,
            ..PoolOptions::default()
        },
    )
    .unwrap();
    let _held = Arc::clone(&pool.inner.permits)
        .acquire_owned()
        .await
        .unwrap();
    let err = pool
        .get()
        .await
        .err()
        .expect("exhausted pool must time out");
    assert!(matches!(err, PostgresError::Unavailable(_)));
}

#[test]
fn sslmode_prefer_require_and_verify_modes_configure_tls_verification_correctly() {
    let prefer = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=prefer",
        PoolOptions::default(),
    )
    .expect("sslmode=prefer should construct");
    assert_eq!(prefer.inner.config.get_ssl_mode(), SslMode::Prefer);
    assert!(!prefer.inner.tls.as_ref().unwrap().verifies_cert());

    let require = Pool::new(
        "postgres://user:pass@db.example.com:5432/db?sslmode=require",
        PoolOptions::default(),
    )
    .expect("sslmode=require should construct");
    assert_eq!(require.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(!require.inner.tls.as_ref().unwrap().verifies_cert());

    for mode in ["verify-ca", "verify-full"] {
        let verified = Pool::new(
            &format!("postgres://user:pass@db.example.com:5432/db?sslmode={mode}"),
            PoolOptions::default(),
        )
        .expect("verify mode should construct");
        assert_eq!(verified.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(verified.inner.tls.as_ref().unwrap().verifies_cert());
    }
}

#[test]
fn require_mode_enforces_tls_even_when_url_says_prefer() {
    let require_pool = Pool::new(
        "postgres://user:pass@db.example.com:5432/db?sslmode=prefer",
        PoolOptions {
            tls: TlsMode::Require,
            ..PoolOptions::default()
        },
    )
    .expect("sslmode=prefer under TlsMode::Require should construct");
    assert_eq!(require_pool.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(!require_pool.inner.tls.as_ref().unwrap().verifies_cert());
}

#[test]
fn pool_options_from_env_values_parses_tls_mode_and_root_ca_pem() {
    let default = PoolOptions::from_env_values(None, None).unwrap();
    assert_eq!(default.tls, TlsMode::Prefer);
    assert!(default.root_ca_pem.is_none());

    let require = PoolOptions::from_env_values(Some("require"), Some("pem-data")).unwrap();
    assert_eq!(require.tls, TlsMode::Require);
    assert_eq!(require.root_ca_pem.as_deref(), Some(b"pem-data".as_slice()));

    let disable = PoolOptions::from_env_values(Some("DISABLE"), Some("  ")).unwrap();
    assert_eq!(disable.tls, TlsMode::Disable);
    assert!(disable.root_ca_pem.is_none());

    assert!(PoolOptions::from_env_values(Some("bogus"), None).is_err());
}

fn der_tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    if body.len() < 0x80 {
        out.push(body.len() as u8);
    } else {
        let len_bytes = (body.len() as u32).to_be_bytes();
        let first_nonzero = len_bytes.iter().position(|&b| b != 0).unwrap_or(3);
        let slice = &len_bytes[first_nonzero..];
        out.push(0x80 | slice.len() as u8);
        out.extend_from_slice(slice);
    }
    out.extend_from_slice(body);
    out
}

fn synthetic_cert(sig_oid: &[u8], params: &[u8]) -> Vec<u8> {
    let tbs = der_tlv(0x30, &[0x02, 0x01, 0x01]);
    let mut sig_alg_body = der_tlv(0x06, sig_oid);
    sig_alg_body.extend_from_slice(params);
    let sig_alg = der_tlv(0x30, &sig_alg_body);
    let sig_val = der_tlv(0x03, &[0x00, 0xaa]);
    let mut cert_body = Vec::new();
    cert_body.extend_from_slice(&tbs);
    cert_body.extend_from_slice(&sig_alg);
    cert_body.extend_from_slice(&sig_val);
    der_tlv(0x30, &cert_body)
}

#[test]
fn channel_binding_selects_hash_per_rfc5929_signature_algorithm() {
    let sha256_cert = synthetic_cert(
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b],
        &[0x05, 0x00],
    );
    assert_eq!(
        tls::tls_server_end_point_bytes(&sha256_cert),
        Some(Sha256::digest(&sha256_cert).to_vec())
    );

    let sha1_cert = synthetic_cert(
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05],
        &[0x05, 0x00],
    );
    assert_eq!(
        tls::tls_server_end_point_bytes(&sha1_cert),
        Some(Sha256::digest(&sha1_cert).to_vec())
    );

    let md5_cert = synthetic_cert(
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x04],
        &[0x05, 0x00],
    );
    assert_eq!(
        tls::tls_server_end_point_bytes(&md5_cert),
        Some(Sha256::digest(&md5_cert).to_vec())
    );

    let sha384_cert = synthetic_cert(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03], &[]);
    assert_eq!(
        tls::tls_server_end_point_bytes(&sha384_cert),
        Some(Sha384::digest(&sha384_cert).to_vec())
    );

    let sha512_cert = synthetic_cert(
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d],
        &[0x05, 0x00],
    );
    assert_eq!(
        tls::tls_server_end_point_bytes(&sha512_cert),
        Some(Sha512::digest(&sha512_cert).to_vec())
    );

    let pss_sha384_params = der_tlv(
        0x30,
        &der_tlv(
            0xa0,
            &der_tlv(
                0x30,
                &der_tlv(
                    0x06,
                    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02],
                ),
            ),
        ),
    );
    let pss_cert = synthetic_cert(
        &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a],
        &pss_sha384_params,
    );
    assert_eq!(
        tls::tls_server_end_point_bytes(&pss_cert),
        Some(Sha384::digest(&pss_cert).to_vec())
    );

    let ed25519_cert = synthetic_cert(&[0x2b, 0x65, 0x70], &[]);
    assert_eq!(tls::tls_server_end_point_bytes(&ed25519_cert), None);
    assert_eq!(tls::tls_server_end_point_bytes(b"not-der"), None);
}

#[test]
fn keyword_ssl_mode_preserves_quoted_whitespace_and_ssl_requirement() {
    let raw = "host=db.example password='two  spaces' sslmode='verify-full'";
    let (rewritten, verify_certs) = parse_url_ssl_mode(raw);
    assert_eq!(verify_certs, Some(true));
    assert_eq!(
        rewritten,
        "host=db.example password='two  spaces' sslmode=require"
    );
    let parsed: Config = rewritten.parse().unwrap();
    assert_eq!(parsed.get_password(), Some(b"two  spaces".as_slice()));

    let (_, uri_verify) = parse_url_ssl_mode("postgres://db/test?sslmode=%76erify-full");
    assert_eq!(uri_verify, Some(true));
    let (_, uri_overridden) =
        parse_url_ssl_mode("postgres://db/test?sslmode=verify-full&sslmode=%72equire");
    assert_eq!(uri_overridden, Some(false));

    for conn in [
        "host=db.example sslmode='require'",
        "host=db.example sslmode = require",
        r"host=db.example sslmode=require password=foo\ sslmode=disable",
        r"host=db.example sslmode=require password=foo?sslmode=disable",
        r"host=db.example password='x\é' sslmode=require",
        "postgres://db/test?sslmode=disable&sslmode=%72equire",
        "postgres://db/test?sslmode=%76erify-full",
    ] {
        let pool = Pool::new(conn, PoolOptions::default()).unwrap();
        assert_eq!(pool.inner.config.get_ssl_mode(), SslMode::Require, "{conn}");
    }
}
