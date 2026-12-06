use std::sync::Arc;

use nessa_aws::{AwsKeys, SecretValue, StaticKeys};
use nessa_kms_aws::{
    fake::{FakeKms, ACCESS_KEY, REGION, SECRET_KEY},
    Kms, KmsConfig, KmsKeyWrap, DEFAULT_CALL_TIMEOUT,
};
use nessa_secrets::{
    application::{
        contract_tests::key_wrap_contract, signer_key, DataKey, KeyWrap, KeyWraps, WrapContext,
        WrapError,
    },
    ScopeClass, SecretRef, SecretScope,
};

const ORG_KEY: &str = "arn:aws:kms:us-test-1:000000000000:key/org";
const CELL_KEY: &str = "alias/nessa-cell";

fn keys(secret: &str) -> Arc<StaticKeys> {
    Arc::new(StaticKeys(AwsKeys {
        access_key: ACCESS_KEY.to_owned(),
        secret_key: SecretValue::new(secret),
        session_token: None,
        expires_at_ms: None,
    }))
}

fn service() -> FakeKms {
    let fake = FakeKms::start(0).unwrap();
    fake.add_key(ORG_KEY).unwrap();
    fake.add_key(CELL_KEY).unwrap();
    fake
}

fn kms(fake: &FakeKms, secret: &str) -> Arc<Kms> {
    Kms::new(
        KmsConfig {
            region: REGION.to_owned(),
            endpoint: Some(fake.endpoint()),
            call_timeout: DEFAULT_CALL_TIMEOUT,
        },
        keys(secret),
    )
    .unwrap()
}

fn wraps(kms: &Arc<Kms>) -> (KmsKeyWrap, KmsKeyWrap) {
    (
        kms.key(ScopeClass::Org, ORG_KEY).unwrap(),
        kms.key(ScopeClass::Cell, CELL_KEY).unwrap(),
    )
}

#[test]
fn spec_dsec_006_key_wraps_kms() {
    let fake = service();
    let (org, cell) = wraps(&kms(&fake, SECRET_KEY));
    key_wrap_contract(Arc::new(org), Arc::new(cell));
}

#[test]
fn spec_dsec_006_a_wrap_opens_only_under_the_key_that_made_it() {
    let fake = service();
    fake.add_key("alias/other").unwrap();
    let kms = kms(&fake, SECRET_KEY);
    let (org, _) = wraps(&kms);
    let at = SecretRef::new(SecretScope::Org, "connector:github").unwrap();
    let context = WrapContext::new("org-1", &at);
    let key = DataKey::generate().unwrap();
    let wrapped = org.wrap(&context, &key).unwrap();
    assert_eq!(
        org.unwrap(&context, &wrapped).unwrap().expose(),
        key.expose()
    );
    let other = kms.key(ScopeClass::Org, "alias/other").unwrap();
    assert!(matches!(
        other.unwrap(&context, &wrapped),
        Err(WrapError::Damaged(_))
    ));
    let missing = kms.key(ScopeClass::Org, "alias/missing").unwrap();
    assert!(matches!(
        missing.wrap(&context, &key),
        Err(WrapError::Refused(_))
    ));
}

#[test]
fn spec_dsec_006_an_outage_and_a_refusal_are_told_apart() {
    let fake = service();
    let (org, _) = wraps(&kms(&fake, SECRET_KEY));
    let at = SecretRef::new(SecretScope::Org, "connector:github").unwrap();
    let context = WrapContext::new("org-1", &at);
    let key = DataKey::generate().unwrap();
    let wrapped = org.wrap(&context, &key).unwrap();

    fake.set_down(true);
    let before = fake.calls();
    assert!(matches!(
        org.unwrap(&context, &wrapped),
        Err(WrapError::Unavailable(_))
    ));
    assert_eq!(fake.calls() - before, 2, "an outage is tried once more");
    fake.set_down(false);
    assert_eq!(
        org.unwrap(&context, &wrapped).unwrap().expose(),
        key.expose()
    );

    for (status, kind, tries, outage) in [
        (400, "ThrottlingException", 2, true),
        (429, "TooManyRequestsException", 2, true),
        (400, "AccessDeniedException", 1, false),
        (400, "KMSInvalidStateException", 1, false),
    ] {
        fake.answer_every_call(status, kind);
        let before = fake.calls();
        let answer = org.unwrap(&context, &wrapped);
        assert_eq!(
            matches!(answer, Err(WrapError::Unavailable(_))),
            outage,
            "{kind}"
        );
        assert_eq!(
            matches!(answer, Err(WrapError::Refused(_))),
            !outage,
            "{kind}"
        );
        assert_eq!(fake.calls() - before, tries, "{kind}");
    }
    fake.set_down(false);

    let session = Kms::new(
        KmsConfig {
            region: REGION.to_owned(),
            endpoint: Some(fake.endpoint()),
            call_timeout: DEFAULT_CALL_TIMEOUT,
        },
        Arc::new(StaticKeys(AwsKeys {
            session_token: Some(SecretValue::new("a-session-token")),
            ..keys(SECRET_KEY).0.clone()
        })),
    )
    .unwrap();
    assert_eq!(
        session
            .key(ScopeClass::Org, ORG_KEY)
            .unwrap()
            .unwrap(&context, &wrapped)
            .unwrap()
            .expose(),
        key.expose()
    );

    let (forged, _) = wraps(&kms(&fake, "another-secret"));
    let before = fake.calls();
    assert!(matches!(
        forged.unwrap(&context, &wrapped),
        Err(WrapError::Refused(_))
    ));
    assert_eq!(fake.calls() - before, 1, "a refusal is not tried again");

    let unreachable = Kms::new(
        KmsConfig {
            region: REGION.to_owned(),
            endpoint: Some("http://127.0.0.1:9".to_owned()),
            call_timeout: DEFAULT_CALL_TIMEOUT,
        },
        keys(SECRET_KEY),
    )
    .unwrap();
    assert!(matches!(
        unreachable
            .key(ScopeClass::Org, ORG_KEY)
            .unwrap()
            .unwrap(&context, &wrapped),
        Err(WrapError::Unavailable(_))
    ));
}

#[test]
fn spec_dsec_006_a_verifier_grant_cannot_open_the_signing_key() {
    let fake = service();
    let (org, cell) = wraps(&kms(&fake, SECRET_KEY));
    let private = signer_key();
    let context = WrapContext::new("org-1", &private);
    let key = DataKey::generate().unwrap();
    let wrapped = org.wrap(&context, &key).unwrap();
    fake.deny_decrypt("subject", private.subject());
    assert!(matches!(
        org.unwrap(&context, &wrapped),
        Err(WrapError::Refused(_))
    ));
    let public = SecretRef::new(SecretScope::Deployment, "deployment-signer-public").unwrap();
    let context = WrapContext::new("org-1", &public);
    let wrapped = org.wrap(&context, &key).unwrap();
    assert_eq!(
        org.unwrap(&context, &wrapped).unwrap().expose(),
        key.expose()
    );
    assert!(KeyWraps::new("org-1", Arc::new(org), "cell-1", Arc::new(cell)).is_ok());
}

#[test]
fn a_key_id_region_or_endpoint_that_is_not_plain_is_refused() {
    let fake = service();
    let kms = kms(&fake, SECRET_KEY);
    for key_id in ["", "a b", "key\n", "k\"ey"] {
        assert!(kms.key(ScopeClass::Org, key_id).is_err(), "{key_id:?}");
    }
    for (region, endpoint) in [
        ("us east", None),
        ("us-east-1", Some("ftp://kms")),
        ("us-east-1", Some("https://kms/path")),
        ("us-east-1", Some("https://user@kms")),
    ] {
        assert!(Kms::new(
            KmsConfig {
                region: region.to_owned(),
                endpoint: endpoint.map(str::to_owned),
                call_timeout: DEFAULT_CALL_TIMEOUT,
            },
            keys(SECRET_KEY),
        )
        .is_err());
    }
}

#[test]
fn spec_dsec_007_the_key_service_is_tried_before_standing_by() {
    let fake = service();
    let kms = kms(&fake, SECRET_KEY);
    let pair = |org: &str, cell: &str| {
        KeyWraps::new(
            "deployment-1",
            Arc::new(kms.key(ScopeClass::Org, org).unwrap()),
            "local",
            Arc::new(kms.key(ScopeClass::Cell, cell).unwrap()),
        )
        .unwrap()
    };
    let before = fake.calls();
    pair(ORG_KEY, CELL_KEY).check().unwrap();
    assert_eq!(fake.calls() - before, 4, "each key wraps and opens once");

    assert!(matches!(
        pair("alias/mistyped", CELL_KEY).check(),
        Err(WrapError::Refused(_))
    ));
    assert!(matches!(
        pair(ORG_KEY, "alias/mistyped").check(),
        Err(WrapError::Refused(_))
    ));
    fake.deny_decrypt("subject", "key-service-check");
    assert!(matches!(
        pair(ORG_KEY, CELL_KEY).check(),
        Err(WrapError::Refused(_))
    ));
    fake.set_down(true);
    assert!(matches!(
        pair(ORG_KEY, CELL_KEY).check(),
        Err(WrapError::Unavailable(_))
    ));
}
