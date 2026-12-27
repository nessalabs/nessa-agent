use super::*;
use crate::env::{Environment, MockEnv};

fn base(provider: Option<&str>) -> MockEnv {
    let env = MockEnv::new()
        .set(key::IDENTITY_ISSUER, "https://id.example")
        .set(key::IDENTITY_CLIENT_ID, "client");
    match provider {
        Some(provider) => env.set(key::IDENTITY_PROVIDER, provider),
        None => env,
    }
}

fn workos_env() -> MockEnv {
    base(Some("workos"))
        .set(key::IDENTITY_ORGANIZATION, "org_1")
        .set(key::IDENTITY_API_KEY, "sk_test")
        .set(key::IDENTITY_TOKEN_AUDIENCE, "environment")
}

const POOL_ISSUER: &str = "https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_pool";

fn cognito_env() -> MockEnv {
    base(Some("cognito"))
        .set(key::IDENTITY_ISSUER, POOL_ISSUER)
        .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool")
}

fn roster_env() -> MockEnv {
    base(Some("oidc"))
        .set(key::IDENTITY_MEMBERS, "roster")
        .set(key::IDENTITY_FIRST_ADMIN, " Ada@Example.COM ")
}

fn loaded(env: &MockEnv) -> HostedIdentity {
    Environment::load(env)
        .unwrap()
        .hosted_identity()
        .cloned()
        .unwrap()
}

fn refusal(env: &MockEnv) -> String {
    Environment::load(env).unwrap_err().to_string()
}

fn names(scopes: &[String]) -> Vec<&str> {
    scopes.iter().map(String::as_str).collect()
}

#[test]
fn no_issuer_is_no_hosted_identity_and_any_other_setting_alone_is_refused() {
    assert_eq!(
        Environment::load(&MockEnv::new())
            .unwrap()
            .hosted_identity(),
        None
    );
    for variable in EVERY_SETTING {
        assert_eq!(
            refusal(&MockEnv::new().set(variable, "value")),
            "an identity setting is set without NESSA_IDENTITY_ISSUER",
            "{variable}"
        );
    }
    assert_eq!(
        refusal(&MockEnv::new().set(key::IDENTITY_ISSUER, "https://id.example")),
        "NESSA_IDENTITY_ISSUER needs NESSA_IDENTITY_CLIENT_ID"
    );
    assert_eq!(
        refusal(&base(Some("okta"))),
        "NESSA_IDENTITY_PROVIDER must be oidc, workos or cognito"
    );
}

#[test]
fn oidc_with_an_organization_reads_membership_from_the_token() {
    for provider in [None, Some("oidc")] {
        let identity = loaded(&base(provider).set(key::IDENTITY_ORGANIZATION, "acme"));
        assert_eq!(identity.issuer(), "https://id.example");
        assert_eq!(identity.client_id(), "client");
        assert_eq!(identity.admin_role(), "admin");
        assert_eq!(identity.organization(), "acme");
        assert_eq!(identity.source(), MembershipSource::Token);
        assert_eq!(
            names(identity.scopes()),
            ["openid", "profile", "email", "offline_access"]
        );
        assert_eq!(
            identity.membership(),
            &HostedMembership::Token {
                organization_claim: "org_id".into(),
                organization: "acme".into(),
                role_claim: "role".into(),
            }
        );
    }
    let named = loaded(
        &base(Some("oidc"))
            .set(key::IDENTITY_ORGANIZATION, "acme")
            .set(key::IDENTITY_ORGANIZATION_CLAIM, "tenant")
            .set(key::IDENTITY_ROLE_CLAIM, "groups")
            .set(key::IDENTITY_ADMIN_ROLE, "owners"),
    );
    assert_eq!(named.admin_role(), "owners");
    assert_eq!(
        named.membership(),
        &HostedMembership::Token {
            organization_claim: "tenant".into(),
            organization: "acme".into(),
            role_claim: "groups".into(),
        }
    );
}

#[test]
fn oidc_without_an_organization_starts_only_with_the_roster() {
    assert_eq!(
        refusal(&base(Some("oidc"))),
        "NESSA_IDENTITY_PROVIDER=oidc without NESSA_IDENTITY_ORGANIZATION needs NESSA_IDENTITY_MEMBERS=roster: otherwise everyone with an account at the issuer would be a member"
    );
    assert_eq!(
        refusal(&base(Some("oidc")).set(key::IDENTITY_ORGANIZATION_CLAIM, "tenant")),
        "NESSA_IDENTITY_ORGANIZATION_CLAIM needs NESSA_IDENTITY_ORGANIZATION"
    );
    let identity = loaded(&roster_env());
    assert_eq!(identity.source(), MembershipSource::Roster);
    assert_eq!(identity.organization(), "client");
    assert_eq!(
        identity.membership(),
        &HostedMembership::Roster {
            tenancy: Tenancy::WholeIssuer {
                organization: "client".into()
            },
            first_admin: NormalizedEmail::parse("ada@example.com").unwrap(),
        }
    );
}

#[test]
fn the_roster_keeps_an_organization_claim_when_one_is_named() {
    let identity = loaded(&roster_env().set(key::IDENTITY_ORGANIZATION, "acme"));
    assert_eq!(identity.source(), MembershipSource::Roster);
    assert_eq!(
        identity.membership(),
        &HostedMembership::Roster {
            tenancy: Tenancy::Claim {
                name: "org_id".into(),
                value: "acme".into()
            },
            first_admin: NormalizedEmail::parse("ada@example.com").unwrap(),
        }
    );
}

#[test]
fn the_roster_needs_a_first_admin_and_the_email_scope() {
    assert_eq!(
        refusal(&base(Some("oidc")).set(key::IDENTITY_MEMBERS, "roster")),
        "NESSA_IDENTITY_MEMBERS=roster needs NESSA_IDENTITY_FIRST_ADMIN"
    );
    for not_an_email in ["ada", "ada@", "a b@example.com", "a@b@c"] {
        assert_eq!(
            refusal(&roster_env().set(key::IDENTITY_FIRST_ADMIN, not_an_email)),
            "NESSA_IDENTITY_FIRST_ADMIN must be one email address",
            "{not_an_email}"
        );
    }
    assert_eq!(
        refusal(&roster_env().set(key::IDENTITY_SCOPES, "openid profile")),
        "NESSA_IDENTITY_MEMBERS=roster needs the email scope in NESSA_IDENTITY_SCOPES: an invite is matched by verified email"
    );
    assert_eq!(
        refusal(&base(Some("oidc")).set(key::IDENTITY_MEMBERS, "listing")),
        "NESSA_IDENTITY_MEMBERS must be roster when it is set"
    );
    assert_eq!(
        refusal(
            &base(Some("oidc"))
                .set(key::IDENTITY_ORGANIZATION, "acme")
                .set(key::IDENTITY_FIRST_ADMIN, "ada@example.com")
        ),
        "NESSA_IDENTITY_FIRST_ADMIN needs NESSA_IDENTITY_MEMBERS=roster"
    );
}

#[test]
fn scopes_are_the_presets_unless_named_and_always_hold_openid_once() {
    let named = loaded(
        &base(Some("oidc"))
            .set(key::IDENTITY_ORGANIZATION, "acme")
            .set(key::IDENTITY_SCOPES, "profile email profile"),
    );
    assert_eq!(names(named.scopes()), ["openid", "profile", "email"]);
    let kept = loaded(
        &base(Some("oidc"))
            .set(key::IDENTITY_ORGANIZATION, "acme")
            .set(key::IDENTITY_SCOPES, "email openid"),
    );
    assert_eq!(names(kept.scopes()), ["openid", "email"]);
    for malformed in ["", " ", "openid  email", "openid\temail", "open\"id", "é"] {
        assert_eq!(
            refusal(
                &base(Some("oidc"))
                    .set(key::IDENTITY_ORGANIZATION, "acme")
                    .set(key::IDENTITY_SCOPES, malformed)
            ),
            "NESSA_IDENTITY_SCOPES must be scope names separated by single spaces",
            "{malformed:?}"
        );
    }
}

#[test]
fn workos_follows_its_feed() {
    let identity = loaded(&workos_env());
    assert_eq!(identity.source(), MembershipSource::Feed);
    assert_eq!(identity.organization(), "org_1");
    assert_eq!(
        names(identity.scopes()),
        ["openid", "profile", "email", "offline_access"]
    );
    assert_eq!(
        identity.membership(),
        &HostedMembership::Feed(WorkosDirectorySettings {
            organization: "org_1".into(),
            api_url: "https://api.workos.com".into(),
            api_key: "sk_test".into(),
            token_audience: "environment".into(),
        })
    );
    let elsewhere = loaded(&workos_env().set(key::IDENTITY_API_URL, "http://127.0.0.1:9"));
    let HostedMembership::Feed(directory) = elsewhere.membership() else {
        panic!("a feed expected")
    };
    assert_eq!(directory.api_url, "http://127.0.0.1:9");
    assert!(!format!("{identity:?} {:?}", identity.membership()).contains("sk_test"));
}

#[test]
fn workos_refuses_a_missing_setting_and_every_setting_it_does_not_read() {
    let without = |variable: &str| {
        [
            (key::IDENTITY_ORGANIZATION, "org_1"),
            (key::IDENTITY_API_KEY, "sk_test"),
            (key::IDENTITY_TOKEN_AUDIENCE, "environment"),
        ]
        .into_iter()
        .filter(|(name, _)| *name != variable)
        .fold(base(Some("workos")), |env, (name, value)| {
            env.set(name, value)
        })
    };
    for (variable, message) in [
        (
            key::IDENTITY_ORGANIZATION,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_ORGANIZATION",
        ),
        (
            key::IDENTITY_API_KEY,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_API_KEY",
        ),
        (
            key::IDENTITY_TOKEN_AUDIENCE,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_TOKEN_AUDIENCE",
        ),
    ] {
        assert_eq!(refusal(&without(variable)), message);
    }
    for (variable, value) in [
        (key::IDENTITY_ORGANIZATION_CLAIM, "tenant"),
        (key::IDENTITY_ROLE_CLAIM, "groups"),
        (key::IDENTITY_MEMBERS, "roster"),
        (key::IDENTITY_FIRST_ADMIN, "ada@example.com"),
        (key::IDENTITY_USER_POOL_ID, "pool"),
    ] {
        assert!(
            refusal(&workos_env().set(variable, value)).starts_with(
                "NESSA_IDENTITY_PROVIDER=workos follows the WorkOS event feed and does not read"
            ),
            "{variable}"
        );
    }
}

#[test]
fn cognito_follows_the_pools_member_list_as_a_whole_issuer() {
    let identity = loaded(&cognito_env());
    assert_eq!(identity.source(), MembershipSource::Listing);
    assert_eq!(identity.organization(), "eu-west-1_pool");
    assert_eq!(identity.admin_role(), "admin");
    assert_eq!(names(identity.scopes()), ["openid", "profile", "email"]);
    assert_eq!(
        identity.membership(),
        &HostedMembership::Listing(CognitoPool {
            organization: "eu-west-1_pool".into(),
            user_pool_id: "eu-west-1_pool".into(),
            region: "eu-west-1".into(),
            api_url: None,
        })
    );
    let elsewhere = loaded(&cognito_env().set(key::IDENTITY_API_URL, "http://127.0.0.1:4010"));
    let HostedMembership::Listing(pool) = elsewhere.membership() else {
        panic!("cognito is a listing");
    };
    assert_eq!(pool.api_url.as_deref(), Some("http://127.0.0.1:4010"));
    let named = loaded(
        &cognito_env()
            .set(key::IDENTITY_ORGANIZATION, "acme")
            .set(key::IDENTITY_ADMIN_ROLE, "admins"),
    );
    assert_eq!(named.organization(), "acme");
    assert_eq!(named.admin_role(), "admins");
}

#[test]
fn cognito_refuses_a_missing_pool_offline_access_and_every_setting_it_does_not_read() {
    assert_eq!(
        refusal(&base(Some("cognito"))),
        "NESSA_IDENTITY_PROVIDER=cognito needs NESSA_IDENTITY_USER_POOL_ID"
    );
    assert_eq!(
        refusal(&cognito_env().set(key::IDENTITY_SCOPES, "openid email offline_access")),
        "NESSA_IDENTITY_PROVIDER=cognito does not support the offline_access scope"
    );
    for (variable, value) in [
        (key::IDENTITY_ORGANIZATION_CLAIM, "tenant"),
        (key::IDENTITY_ROLE_CLAIM, "groups"),
        (key::IDENTITY_MEMBERS, "roster"),
        (key::IDENTITY_FIRST_ADMIN, "ada@example.com"),
        (key::IDENTITY_API_KEY, "sk_test"),
        (key::IDENTITY_TOKEN_AUDIENCE, "environment"),
    ] {
        assert!(
            refusal(&cognito_env().set(variable, value)).starts_with(
                "NESSA_IDENTITY_PROVIDER=cognito follows the user pool's member list and does not read"
            ),
            "{variable}"
        );
    }
}

#[test]
fn spec_idp_004_cognito_takes_its_region_from_the_pool_id_and_refuses_another_issuer() {
    for (pool, region) in [
        ("us-west-2_AbCd12345", "us-west-2"),
        ("us-gov-west-1_a", "us-gov-west-1"),
    ] {
        let issuer = format!("https://cognito-idp.{region}.amazonaws.com/{pool}");
        let identity = loaded(
            &base(Some("cognito"))
                .set(key::IDENTITY_ISSUER, issuer)
                .set(key::IDENTITY_USER_POOL_ID, pool),
        );
        let HostedMembership::Listing(read) = identity.membership() else {
            panic!("cognito is a listing");
        };
        assert_eq!(read.region, region);
    }
    for pool in [
        "pool",
        "_pool",
        "eu-west-1_",
        "eu-west-1_po_ol",
        "eu-west-1_po-ol",
        "EU-WEST-1_pool",
        "eu west 1_pool",
        "eu-west-1/_pool",
        "eu-west-1_pooooooooooooooooooooooooooooooooooooooooooooooool",
    ] {
        assert!(
            refusal(&cognito_env().set(key::IDENTITY_USER_POOL_ID, pool))
                .starts_with("NESSA_IDENTITY_USER_POOL_ID must be a Cognito user pool id"),
            "{pool}"
        );
    }
    for issuer in [
        "https://id.example",
        "https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_other",
        "https://cognito-idp.us-west-2.amazonaws.com/eu-west-1_pool",
        "https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_pool/",
        "http://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_pool",
        "https://cognito-idp.eu-west-1.amazonaws.com.evil.example/eu-west-1_pool",
    ] {
        assert!(
            refusal(&cognito_env().set(key::IDENTITY_ISSUER, issuer))
                .starts_with("NESSA_IDENTITY_ISSUER must be the user pool's own issuer"),
            "{issuer}"
        );
    }
}

#[test]
fn oidc_refuses_the_settings_of_another_preset() {
    for (variable, value) in [
        (key::IDENTITY_USER_POOL_ID, "pool"),
        (key::IDENTITY_API_URL, "https://api.example"),
        (key::IDENTITY_API_KEY, "sk_test"),
        (key::IDENTITY_TOKEN_AUDIENCE, "environment"),
    ] {
        assert!(
            refusal(
                &base(Some("oidc"))
                    .set(key::IDENTITY_ORGANIZATION, "acme")
                    .set(variable, value)
            )
            .starts_with("NESSA_IDENTITY_PROVIDER=oidc does not read"),
            "{variable}"
        );
    }
}

#[test]
fn cognito_follows_aws_endpoint_url_for_issuer_and_api_url() {
    for (raw_endpoint, canonical) in [
        ("http://127.0.0.1:4566", "http://127.0.0.1:4566"),
        ("http://localhost:4566/", "http://localhost:4566"),
        ("http://[::1]:4566", "http://[::1]:4566"),
        ("https://127.0.0.1:4566", "https://127.0.0.1:4566"),
    ] {
        let issuer = format!("{canonical}/eu-west-1_pool");
        let env = base(Some("cognito"))
            .set(key::AWS_ENDPOINT_URL, raw_endpoint)
            .set(key::IDENTITY_ISSUER, &issuer)
            .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool");
        let identity = loaded(&env);
        assert_eq!(identity.issuer(), issuer);
        assert_eq!(
            identity.membership(),
            &HostedMembership::Listing(CognitoPool {
                organization: "eu-west-1_pool".into(),
                user_pool_id: "eu-west-1_pool".into(),
                region: "eu-west-1".into(),
                api_url: Some(canonical.into()),
            })
        );
    }

    for bad_issuer in [
        POOL_ISSUER,
        "http://127.0.0.1:4566/eu-west-1_other",
        "http://localhost:4566/eu-west-1_pool",
        "http://127.0.0.1:4566/eu-west-1_pool/",
        "https://id.example/eu-west-1_pool",
    ] {
        let env = base(Some("cognito"))
            .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
            .set(key::IDENTITY_ISSUER, bad_issuer)
            .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool");
        assert!(
            refusal(&env).starts_with("NESSA_IDENTITY_ISSUER must be the user pool's own issuer"),
            "{bad_issuer}"
        );
    }

    assert_eq!(
        refusal(
            &base(Some("cognito"))
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
                .set(key::IDENTITY_ISSUER, "http://127.0.0.1:4566/eu-west-1_pool")
                .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool")
                .set(key::IDENTITY_API_URL, "http://127.0.0.1:4566")
        ),
        "AWS_ENDPOINT_URL cannot be combined with NESSA_IDENTITY_API_URL under NESSA_IDENTITY_PROVIDER=cognito"
    );

    assert_eq!(
        refusal(
            &base(Some("cognito"))
                .set(key::PUBLIC_ORIGIN, "https://team.example.com")
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
                .set(key::IDENTITY_ISSUER, "http://127.0.0.1:4566/eu-west-1_pool")
                .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool")
        ),
        "AWS_ENDPOINT_URL cannot be set with NESSA_PUBLIC_ORIGIN"
    );

    for bad_endpoint in [
        "http://floci:4566",
        "http://10.0.0.5:4566",
        "http://127.0.0.2:4566",
        "http://[::2]:4566",
        "http://localhost.:4566",
        "https://cognito-idp.eu-west-1.amazonaws.com",
        "http://127.0.0.1:4566/prefix",
        "http://127.0.0.1:4566?x=1",
        "http://127.0.0.1:4566#frag",
        "http://user@127.0.0.1:4566",
        "http://:pass@127.0.0.1:4566",
        "http://localhost:",
        "http://127.0.0.1\\injected",
        "ftp://127.0.0.1:4566",
    ] {
        let env = base(Some("cognito"))
            .set(key::AWS_ENDPOINT_URL, bad_endpoint)
            .set(key::IDENTITY_ISSUER, "http://127.0.0.1:4566/eu-west-1_pool")
            .set(key::IDENTITY_USER_POOL_ID, "eu-west-1_pool");
        assert_eq!(
            refusal(&env),
            "AWS_ENDPOINT_URL must be a loopback http or https origin with no path",
            "{bad_endpoint}"
        );
    }

    let workos = loaded(
        &workos_env()
            .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
            .set(key::IDENTITY_API_URL, "http://127.0.0.1:4010"),
    );
    assert_eq!(workos.issuer(), "https://id.example");
    let oidc = loaded(&roster_env().set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566"));
    assert_eq!(oidc.issuer(), "https://id.example");
}
