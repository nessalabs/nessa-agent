use super::test_support::{Provider, Signer, ISSUER};
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

const NOW: u64 = 1_000_000;

fn settings() -> OidcSettings {
    OidcSettings {
        issuer: ISSUER.into(),
        client_id: "client-1".into(),
        token_audience: "client-1".into(),
        audience: "acme".into(),
        tenancy: Tenancy::Claim {
            name: "org_id".into(),
            value: "org_acme".into(),
        },
        role_claim: Some("role".into()),
        admin_role: "admin".into(),
        name_claims: default_name_claims(),
        email_trust: EmailTrust::Claim,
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
        issuer: ISSUER.into(),
        discovery: json!({"issuer": discovered_issuer, "jwks_uri": format!("{ISSUER}/jwks")}),
        jwks: std::sync::Mutex::new(
            json!({"keys": signers.iter().map(|s| s.jwk()).collect::<Vec<_>>()}),
        ),
        reads: AtomicUsize::new(0),
    });
    (OidcVerifier::new(settings(), provider.clone()), provider)
}

fn verifier_of(settings: OidcSettings, signer: &Signer) -> OidcVerifier {
    OidcVerifier::new(settings, Provider::serving(&[signer]))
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
            profile: ExternalProfile::default(),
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
        scopes: vec!["profile".into(), "email".into(), "offline_access".into()],
    };
    let provider = Arc::new(Provider {
        issuer: ISSUER.into(),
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

#[tokio::test]
async fn a_role_claim_is_one_string_or_a_list_and_admin_when_any_value_is_the_admin_role() {
    let signer = Signer::new("k1");
    let groups = OidcSettings {
        role_claim: Some("cognito:groups".into()),
        admin_role: "admins".into(),
        ..settings()
    };
    let verifier = verifier_of(groups, &signer);
    for (value, role) in [
        (json!(["staff", "admins"]), ExternalRole::Admin),
        (json!(["admins"]), ExternalRole::Admin),
        (json!("admins"), ExternalRole::Admin),
        (json!(["staff", "Admins"]), ExternalRole::Member),
        (json!([]), ExternalRole::Member),
        (json!("staff"), ExternalRole::Member),
        (json!([["admins"]]), ExternalRole::Member),
        (json!({"admins": true}), ExternalRole::Member),
        (json!(true), ExternalRole::Member),
    ] {
        let token = signer.sign(with(claims(), "cognito:groups", value.clone()));
        assert_eq!(check(&verifier, token).await.unwrap().role, role, "{value}");
    }
    let absent = check(&verifier, signer.sign(claims())).await.unwrap();
    assert_eq!(absent.role, ExternalRole::Member);
}

#[tokio::test]
async fn a_whole_issuer_needs_no_organization_claim_and_a_claimed_tenancy_still_refuses_another() {
    let signer = Signer::new("k1");
    let whole = OidcSettings {
        tenancy: Tenancy::WholeIssuer {
            organization: "acme-pool".into(),
        },
        ..settings()
    };
    let verifier = verifier_of(whole, &signer);
    let mut bare = claims();
    bare.as_object_mut().unwrap().remove("org_id");
    let identity = check(&verifier, signer.sign(bare.clone())).await.unwrap();
    assert_eq!(identity.organization, "acme-pool");
    let elsewhere = check(
        &verifier,
        signer.sign(with(claims(), "org_id", json!("org_other"))),
    )
    .await
    .unwrap();
    assert_eq!(elsewhere.organization, "acme-pool");
    let claimed = verifier_of(settings(), &signer);
    for token in [bare, with(claims(), "org_id", json!("org_other"))] {
        assert_eq!(
            check(&claimed, signer.sign(token)).await,
            Err(AccessError::InvalidCredential)
        );
    }
}

#[tokio::test]
async fn the_name_is_the_first_name_claim_that_holds_text() {
    let signer = Signer::new("k1");
    let verifier = verifier_of(settings(), &signer);
    let name = |token: Value| {
        let verifier = &verifier;
        let signer = &signer;
        async move {
            check(verifier, signer.sign(token))
                .await
                .unwrap()
                .profile
                .display_name
        }
    };
    let both = with(
        with(claims(), "name", json!("  Ada Lovelace ")),
        "preferred_username",
        json!("ada"),
    );
    assert_eq!(name(both).await.as_deref(), Some("Ada Lovelace"));
    let fallback = with(claims(), "preferred_username", json!("ada"));
    assert_eq!(name(fallback).await.as_deref(), Some("ada"));
    let blank = with(
        with(claims(), "name", json!("   ")),
        "preferred_username",
        json!("ada"),
    );
    assert_eq!(name(blank).await.as_deref(), Some("ada"));
    let wrong_type = with(claims(), "name", json!(["Ada"]));
    assert_eq!(name(wrong_type).await, None);
    let long = with(claims(), "name", json!("x".repeat(257)));
    assert_eq!(name(long).await, None);
    assert_eq!(name(claims()).await, None);
}

#[tokio::test]
async fn an_email_counts_only_under_the_deployments_email_rule() {
    let signer = Signer::new("k1");
    let email = |trust: EmailTrust, token: Value| {
        let signer = &signer;
        async move {
            let verifier = verifier_of(
                OidcSettings {
                    email_trust: trust,
                    ..settings()
                },
                signer,
            );
            check(&verifier, signer.sign(token))
                .await
                .unwrap()
                .profile
                .email
        }
    };
    let address = with(claims(), "email", json!(" Ada@Example.COM "));
    let verified = with(address.clone(), "email_verified", json!(true));
    assert_eq!(
        email(EmailTrust::Claim, verified.clone()).await.as_deref(),
        Some("ada@example.com")
    );
    for unverified in [
        address.clone(),
        with(address.clone(), "email_verified", json!(false)),
        with(address.clone(), "email_verified", json!("true")),
        with(address.clone(), "email_verified", json!(1)),
    ] {
        assert_eq!(email(EmailTrust::Claim, unverified).await, None);
    }
    assert_eq!(email(EmailTrust::None, verified).await, None);
    let malformed = with(
        with(claims(), "email", json!("ada@@example.com")),
        "email_verified",
        json!(true),
    );
    assert_eq!(email(EmailTrust::Claim, malformed).await, None);
}

#[test]
fn spec_idp_013_microsofts_own_word_on_an_email_counts_only_from_microsoft() {
    let token = |claim: Value| {
        let mut token = json!({"email": "ada@example.com"});
        token
            .as_object_mut()
            .unwrap()
            .extend(claim.as_object().unwrap().clone());
        token.as_object().unwrap().clone()
    };
    let entra = "https://login.microsoftonline.com/9f1c/v2.0";
    for yes in [json!(true), json!(1), json!("1"), json!("true")] {
        let claims = token(json!({ "xms_edov": yes }));
        assert_eq!(
            email_of(&claims, EmailTrust::Claim, entra).as_deref(),
            Some("ada@example.com")
        );
        for other in [
            ISSUER,
            "https://login.microsoftonline.com.example.net/v2.0",
            "http://login.microsoftonline.com/9f1c/v2.0",
        ] {
            assert_eq!(email_of(&claims, EmailTrust::Claim, other), None, "{other}");
        }
        assert_eq!(email_of(&claims, EmailTrust::None, entra), None);
    }
    for no in [
        json!({}),
        json!({ "xms_edov": false }),
        json!({ "xms_edov": "0" }),
        json!({ "xms_edov": 2 }),
        json!({ "xms_edov": true, "email_verified": false }),
    ] {
        assert_eq!(email_of(&token(no), EmailTrust::Claim, entra), None);
    }
}

#[tokio::test]
async fn a_repeated_profile_or_group_claim_is_refused_whole() {
    let signer = Signer::new("k1");
    let groups = OidcSettings {
        role_claim: Some("cognito:groups".into()),
        ..settings()
    };
    let verifier = verifier_of(groups, &signer);
    let header = format!(r#"{{"alg":"ES256","kid":"{}"}}"#, signer.kid);
    let text = claims().to_string();
    let rest = &text[1..text.len() - 1];
    for repeated in [
        r#""cognito:groups":["staff"],"cognito:groups":["admin"]"#,
        r#""email":"a@example.com","email":"b@example.com","email_verified":true"#,
        r#""email_verified":false,"email_verified":true"#,
        r#""name":"Ada","name":"Eve""#,
    ] {
        let twice = format!("{{{rest},{repeated}}}");
        assert_eq!(
            check(&verifier, signer.sign_text(&header, &twice)).await,
            Err(AccessError::InvalidCredential),
            "{repeated}"
        );
    }
}
