use super::*;

#[test]
fn default_pool_requires_tls_and_rejects_sslmode_disable() {
    let options = PoolOptions::default();
    assert_eq!(options.tls, TlsMode::Require);
    assert!(options.acquire_timeout > Duration::ZERO);

    let err = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
        PoolOptions::default(),
    )
    .err()
    .expect("sslmode=disable must be rejected when TlsMode::Require is active");
    assert!(matches!(err, PostgresError::Invalid(_)));

    let tls_pool = Pool::new(
        "postgres://user:pass@db.example.com:5432/db",
        PoolOptions::default(),
    )
    .expect("default TLS pool should construct");
    assert_eq!(tls_pool.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(tls_pool.inner.tls.is_some());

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
fn sslmode_prefer_and_verify_modes_configure_tls_verification_correctly() {
    let prefer = Pool::new(
        "postgres://user:pass@127.0.0.1:5432/db?sslmode=prefer",
        PoolOptions::default(),
    )
    .expect("sslmode=prefer should construct");
    assert_eq!(prefer.inner.config.get_ssl_mode(), SslMode::Require);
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
fn default_tls_verifies_certs_and_prefer_does_not_downgrade_to_plaintext() {
    let default_pool = Pool::new(
        "postgres://user:pass@db.example.com:5432/db",
        PoolOptions::default(),
    )
    .expect("default URL without sslmode should construct");
    assert_eq!(default_pool.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(default_pool.inner.tls.as_ref().unwrap().verifies_cert());

    let prefer_pool = Pool::new(
        "postgres://user:pass@db.example.com:5432/db?sslmode=prefer",
        PoolOptions::default(),
    )
    .expect("sslmode=prefer under TlsMode::Require should construct");
    assert_eq!(prefer_pool.inner.config.get_ssl_mode(), SslMode::Require);
    assert!(!prefer_pool.inner.tls.as_ref().unwrap().verifies_cert());
}
