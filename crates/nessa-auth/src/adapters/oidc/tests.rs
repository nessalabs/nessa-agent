use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

const ISSUER: &str = "https://idp.example";
const NOW: u64 = 1_000_000;

struct Signer {
    pair: EcdsaKeyPair,
    kid: String,
}

impl Signer {
    fn new(kid: &str) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        Self {
            pair,
            kid: kid.into(),
        }
    }
    fn jwk(&self) -> Value {
        let point = self.pair.public_key().as_ref();
        json!({"kty": "EC", "crv": "P-256", "kid": self.kid, "use": "sig",
               "x": URL_SAFE_NO_PAD.encode(&point[1..33]), "y": URL_SAFE_NO_PAD.encode(&point[33..])})
    }
    fn sign_with(&self, header: Value, claims: Value) -> String {
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .unwrap();
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
    fn sign(&self, claims: Value) -> String {
        self.sign_with(json!({"alg": "ES256", "kid": self.kid}), claims)
    }
    fn sign_text(&self, header: &str, claims: &str) -> String {
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .unwrap();
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
}

struct Provider {
    discovery: Value,
    jwks: std::sync::Mutex<Value>,
    reads: AtomicUsize,
}

impl JsonFetch for Provider {
    fn get<'a>(&'a self, url: &'a str) -> PortFuture<'a, Vec<u8>> {
        Box::pin(async move {
            if url == format!("{ISSUER}/.well-known/openid-configuration") {
                return Ok(self.discovery.to_string().into_bytes());
            }
            if url == format!("{ISSUER}/jwks") {
                self.reads.fetch_add(1, Ordering::SeqCst);
                return Ok(self.jwks.lock().unwrap().to_string().into_bytes());
            }
            Err(AccessError::Unavailable)
        })
    }
}

fn settings() -> OidcSettings {
    OidcSettings {
        issuer: ISSUER.into(),
        client_id: "client-1".into(),
        token_audience: "client-1".into(),
        audience: "acme".into(),
        organization_claim: "org_id".into(),
        organization: "org_acme".into(),
        role_claim: Some("role".into()),
        admin_role: "admin".into(),
        scopes: vec!["profile".into()],
        authorize_parameters: vec![("organization_id".into(), "org_acme".into())],
        presented_token: PresentedToken::IdToken,
    }
}

fn verifier(signers: &[&Signer]) -> (OidcVerifier, Arc<Provider>) {
    verifier_with(signers, ISSUER)
}

fn verifier_with(signers: &[&Signer], discovered_issuer: &str) -> (OidcVerifier, Arc<Provider>) {
    let provider = Arc::new(Provider {
        discovery: json!({"issuer": discovered_issuer, "jwks_uri": format!("{ISSUER}/jwks")}),
        jwks: std::sync::Mutex::new(
            json!({"keys": signers.iter().map(|s| s.jwk()).collect::<Vec<_>>()}),
        ),
        reads: AtomicUsize::new(0),
    });
    (OidcVerifier::new(settings(), provider.clone()), provider)
}

fn claims() -> Value {
    json!({"iss": ISSUER, "aud": "client-1", "sub": "user_1", "org_id": "org_acme",
           "role": "member", "iat": NOW - 10, "exp": NOW + 300})
}

fn with(mut value: Value, key: &str, new: Value) -> Value {
    value[key] = new;
    value
}

fn evidence(token: String) -> CredentialEvidence {
    CredentialEvidence::new(token.into_bytes()).unwrap()
}

async fn check(verifier: &OidcVerifier, token: String) -> Result<ExternalIdentity, AccessError> {
    verifier.verify(&evidence(token), NOW).await
}

#[tokio::test]
async fn a_valid_token_names_the_person_their_organization_and_expiry() {
    let signer = Signer::new("k1");
    let (verifier, _) = verifier(&[&signer]);
    let identity = check(&verifier, signer.sign(claims())).await.unwrap();
    assert_eq!(
        identity,
        ExternalIdentity {
            issuer: ISSUER.into(),
            subject: "user_1".into(),
            organization: "org_acme".into(),
            role: ExternalRole::Member,
            issued_at: NOW - 10,
            expires_at: NOW + 300,
        }
    );
    let admin = check(
        &verifier,
        signer.sign(with(claims(), "role", json!("admin"))),
    )
    .await
    .unwrap();
    assert_eq!(admin.role, ExternalRole::Admin);
    let odd = check(
        &verifier,
        signer.sign(with(claims(), "role", json!("owner"))),
    )
    .await
    .unwrap();
    assert_eq!(odd.role, ExternalRole::Member);
}

#[tokio::test]
async fn every_claim_check_refuses_its_own_mismatch() {
    let signer = Signer::new("k1");
    let (verifier, _) = verifier(&[&signer]);
    let refused = [
        with(claims(), "iss", json!("https://idp.example/")),
        with(claims(), "aud", json!("client-2")),
        with(claims(), "aud", json!(["client-1", "client-2"])),
        with(
            with(claims(), "aud", json!(["client-1", "client-2"])),
            "azp",
            json!("client-2"),
        ),
        with(claims(), "azp", json!("client-2")),
        with(claims(), "exp", json!(NOW)),
        with(claims(), "nbf", json!(NOW + 61)),
        with(claims(), "iat", json!(NOW + 61)),
        with(claims(), "sub", json!("")),
        with(claims(), "org_id", json!("org_other")),
    ];
    for token in refused {
        assert_eq!(
            check(&verifier, signer.sign(token.clone())).await,
            Err(AccessError::InvalidCredential),
            "{token}"
        );
    }
    let mut no_org = claims();
    no_org.as_object_mut().unwrap().remove("org_id");
    assert!(check(&verifier, signer.sign(no_org)).await.is_err());
    let shared = with(
        with(claims(), "aud", json!(["client-1", "client-2"])),
        "azp",
        json!("client-1"),
    );
    assert!(check(&verifier, signer.sign(shared)).await.is_ok());
}

#[tokio::test]
async fn a_forged_or_downgraded_signature_is_refused() {
    let signer = Signer::new("k1");
    let stranger = Signer::new("k1");
    let (verifier, _) = verifier(&[&signer]);
    assert!(check(&verifier, stranger.sign(claims())).await.is_err());
    for alg in ["none", "HS256", "RS256"] {
        let token = signer.sign_with(json!({"alg": alg, "kid": "k1"}), claims());
        assert!(check(&verifier, token).await.is_err(), "{alg}");
    }
    let token = signer.sign(claims());
    let parts: Vec<&str> = token.split('.').collect();
    let tampered = format!(
        "{}.{}.{}",
        parts[0],
        URL_SAFE_NO_PAD.encode(with(claims(), "sub", json!("user_2")).to_string()),
        parts[2]
    );
    assert!(check(&verifier, tampered).await.is_err());
    let critical = signer.sign_with(
        json!({"alg": "ES256", "kid": "k1", "crit": ["b64"]}),
        claims(),
    );
    assert!(check(&verifier, critical).await.is_err());
}

#[tokio::test]
async fn a_discovery_document_for_another_issuer_is_unavailable_not_trusted() {
    let signer = Signer::new("k1");
    let (verifier, _) = verifier_with(&[&signer], "https://evil.example");
    assert_eq!(
        check(&verifier, signer.sign(claims())).await,
        Err(AccessError::Unavailable)
    );
}

#[tokio::test]
async fn an_unknown_kid_reads_the_keys_again_at_most_every_thirty_seconds() {
    let old = Signer::new("k1");
    let new = Signer::new("k2");
    let (verifier, provider) = verifier(&[&old]);
    assert!(check(&verifier, old.sign(claims())).await.is_ok());
    assert_eq!(provider.reads.load(Ordering::SeqCst), 1);
    *provider.jwks.lock().unwrap() = json!({"keys": [old.jwk(), new.jwk()]});
    assert!(check(&verifier, new.sign(claims())).await.is_err());
    assert_eq!(provider.reads.load(Ordering::SeqCst), 1);
    let later = with(
        with(claims(), "iat", json!(NOW + 20)),
        "exp",
        json!(NOW + 400),
    );
    assert!(verifier
        .verify(&evidence(new.sign(later)), NOW + 31)
        .await
        .is_ok());
    assert_eq!(provider.reads.load(Ordering::SeqCst), 2);
}

#[test]
fn the_descriptor_always_asks_for_openid_and_names_no_vendor() {
    let (verifier, _) = verifier(&[]);
    let descriptor = verifier.descriptor();
    assert_eq!(
        descriptor.scopes,
        vec!["openid".to_owned(), "profile".to_owned()]
    );
    assert_eq!(descriptor.audience, "acme");
    assert_eq!(
        descriptor.authorize_parameters,
        vec![("organization_id".to_owned(), "org_acme".to_owned())]
    );
}

#[tokio::test]
async fn a_key_the_provider_withdrew_stops_working_once_the_keys_are_too_old() {
    let withdrawn = Signer::new("k1");
    let kept = Signer::new("k2");
    let (verifier, provider) = verifier(&[&withdrawn, &kept]);
    assert!(check(&verifier, withdrawn.sign(claims())).await.is_ok());
    *provider.jwks.lock().unwrap() = json!({"keys": [kept.jwk()]});
    let at = |now: u64| with(with(claims(), "iat", json!(now)), "exp", json!(now + 600));
    assert!(
        verifier
            .verify(&evidence(withdrawn.sign(at(NOW + 200))), NOW + 200)
            .await
            .is_ok(),
        "within the keys' age the cached key still answers"
    );
    assert_eq!(provider.reads.load(Ordering::SeqCst), 1);
    assert!(verifier
        .verify(&evidence(withdrawn.sign(at(NOW + 301))), NOW + 301)
        .await
        .is_err());
    assert_eq!(provider.reads.load(Ordering::SeqCst), 2);
    assert!(verifier
        .verify(&evidence(kept.sign(at(NOW + 302))), NOW + 302)
        .await
        .is_ok());
    assert_eq!(provider.reads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn keys_too_old_to_trust_are_not_used_when_the_provider_does_not_answer() {
    let signer = Signer::new("k1");
    let (verifier, provider) = verifier(&[&signer]);
    assert!(check(&verifier, signer.sign(claims())).await.is_ok());
    *provider.jwks.lock().unwrap() = json!("not a key set");
    let later = with(
        with(claims(), "iat", json!(NOW + 400)),
        "exp",
        json!(NOW + 900),
    );
    assert_eq!(
        verifier
            .verify(&evidence(signer.sign(later)), NOW + 400)
            .await,
        Err(AccessError::Unavailable)
    );
}

#[tokio::test]
async fn workos_signs_in_with_its_access_token_and_never_its_id_token() {
    let signer = Signer::new("k1");
    let workos = crate::adapters::workos::WorkosSettings {
        issuer: ISSUER.into(),
        client_id: "client_app".into(),
        token_audience: "client_environment".into(),
        audience: "acme".into(),
        organization: "org_acme".into(),
        admin_role: "admin".into(),
    };
    let provider = Arc::new(Provider {
        discovery: json!({"issuer": ISSUER, "jwks_uri": format!("{ISSUER}/jwks")}),
        jwks: std::sync::Mutex::new(json!({"keys": [signer.jwk()]})),
        reads: AtomicUsize::new(0),
    });
    let verifier = OidcVerifier::new(workos.oidc(), provider);
    assert_eq!(
        verifier.descriptor().presented_token,
        PresentedToken::AccessToken
    );
    let access = signer.sign_with(
        json!({"alg": "ES256", "kid": "k1", "typ": "at+jwt"}),
        json!({"iss": ISSUER, "aud": "client_environment", "sub": "user_1", "client_id": "client_app",
               "org_id": "org_acme", "sid": "consent_1", "jti": "j1",
               "iat": NOW - 10, "exp": NOW + 300}),
    );
    let identity = check(&verifier, access).await.unwrap();
    assert_eq!(identity.organization, "org_acme");
    assert_eq!(identity.role, ExternalRole::Member);
    for (aud, client) in [
        ("client_app", "client_app"),
        ("client_environment", "client_other"),
        ("client_other", "client_app"),
    ] {
        let wrong = signer.sign_with(
            json!({"alg": "ES256", "kid": "k1", "typ": "at+jwt"}),
            json!({"iss": ISSUER, "aud": aud, "sub": "user_1", "client_id": client,
                   "org_id": "org_acme", "iat": NOW - 10, "exp": NOW + 300}),
        );
        assert_eq!(
            check(&verifier, wrong).await,
            Err(AccessError::InvalidCredential),
            "aud {aud}, client_id {client}"
        );
    }
    let without_client = signer.sign_with(
        json!({"alg": "ES256", "kid": "k1", "typ": "at+jwt"}),
        json!({"iss": ISSUER, "aud": "client_environment", "sub": "user_1",
               "org_id": "org_acme", "iat": NOW - 10, "exp": NOW + 300}),
    );
    assert_eq!(
        check(&verifier, without_client).await,
        Err(AccessError::InvalidCredential)
    );
    let id_token = signer.sign(json!({"iss": ISSUER, "aud": "client_app", "sub": "user_1",
        "name": "Ada", "email": "ada@example.com", "email_verified": true,
        "iat": NOW - 10, "exp": NOW + 300}));
    assert_eq!(
        check(&verifier, id_token).await,
        Err(AccessError::InvalidCredential)
    );
}

#[tokio::test]
async fn a_signed_token_that_repeats_a_claim_or_header_field_is_refused_in_either_order() {
    let signer = Signer::new("k1");
    let (verifier, _) = verifier(&[&signer]);
    let header = format!(r#"{{"alg":"ES256","kid":"{}"}}"#, signer.kid);
    let without = |key: &str| {
        let mut rest = claims();
        rest.as_object_mut().unwrap().remove(key);
        let text = rest.to_string();
        text[1..text.len() - 1].to_owned()
    };
    for (key, repeated) in [
        ("role", r#""role":"member","role":"admin""#),
        ("role", r#""role":"admin","role":"member""#),
        ("role", r#""role":"admin","role":"admin""#),
        ("org_id", r#""org_id":"org_acme","org_id":"org_other""#),
        ("aud", r#""aud":"client-1","aud":"client-1""#),
        ("exp", r#""exp":1,"exp":99999999999"#),
    ] {
        let single = repeated.split(',').next().unwrap();
        let once = format!("{{{},{single}}}", without(key));
        let twice = format!("{{{},{repeated}}}", without(key));
        if key != "exp" {
            assert!(
                check(&verifier, signer.sign_text(&header, &once))
                    .await
                    .is_ok(),
                "{single}"
            );
        }
        assert!(
            check(&verifier, signer.sign_text(&header, &twice))
                .await
                .is_err(),
            "{repeated}"
        );
    }
    let doubled = format!(r#"{{"alg":"ES256","alg":"ES256","kid":"{}"}}"#, signer.kid);
    let whole = claims().to_string();
    assert!(check(&verifier, signer.sign_text(&header, &whole))
        .await
        .is_ok());
    assert!(check(&verifier, signer.sign_text(&doubled, &whole))
        .await
        .is_err());
}
