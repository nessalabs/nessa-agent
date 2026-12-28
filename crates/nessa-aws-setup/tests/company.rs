use nessa_aws_setup::domain::{CompanySignIn, MisspeltSignIn};
use serde_json::Value;

const ISSUER: &str = "https://acme.okta.com";

fn read(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn spec_awsdep_023_what_an_address_and_a_client_id_may_be() {
    for issuer in [
        ISSUER,
        "https://login.microsoftonline.com/9f1c/v2.0",
        "https://acme.eu.auth0.com/",
        "https://id.example.com:8443/realms/a_b~c",
    ] {
        let sign_in = CompanySignIn::new(issuer, "nessa").unwrap();
        assert_eq!((sign_in.issuer(), sign_in.client_id()), (issuer, "nessa"));
    }
    let long = format!("https://{}", "a".repeat(505));
    for issuer in [
        "",
        "https://",
        "https:///path",
        "http://acme.okta.com",
        "acme.okta.com",
        "https://acme.okta.com?tenant=1",
        "https://acme.okta.com/'; reboot",
        "https://acme.okta.com\n",
        "https://user@acme.okta.com",
        "https://acme okta.com",
        long.as_str(),
    ] {
        assert_eq!(
            CompanySignIn::new(issuer, "nessa"),
            Err(MisspeltSignIn::Issuer),
            "{issuer}"
        );
    }
    for id in ["0oa1b2c3", "api://nessa.app@acme"] {
        assert!(CompanySignIn::new(ISSUER, id).is_ok(), "{id}");
    }
    for id in ["", "with space", "quote'", &"a".repeat(257)] {
        assert_eq!(
            CompanySignIn::new(ISSUER, id),
            Err(MisspeltSignIn::ClientId),
            "{id}"
        );
    }
}

#[test]
fn spec_awsdep_025_what_an_enterprise_may_be_called() {
    let company = || CompanySignIn::new(ISSUER, "nessa").unwrap();
    assert_eq!(company().enterprise_name(), None);
    let longest = "é".repeat(64);
    for name in [
        "A",
        "Acme Group",
        "Café “Zoë” $HOME & Co.",
        longest.as_str(),
    ] {
        let named = company().starting(Some(name)).unwrap();
        assert_eq!(named.enterprise_name(), Some(name));
        let spelled = named.as_the_provider_spells("https://acme.okta.com/");
        assert_eq!(spelled.unwrap().enterprise_name(), Some(name));
    }
    let long = "a".repeat(65);
    for name in [
        "",
        " Acme",
        "Acme ",
        "Bob's",
        "two\nlines",
        "a\tb",
        "a\u{7f}b",
        "a\u{85}b",
        "a\0",
        long.as_str(),
    ] {
        assert_eq!(
            company().starting(Some(name)),
            Err(MisspeltSignIn::EnterpriseName),
            "{name}"
        );
    }
}

#[test]
fn spec_awsdep_023_only_a_last_slash_may_differ() {
    let at = |issuer: &str| CompanySignIn::new(issuer, "nessa").unwrap();
    let same = |one: &str, other: &str| at(one).is_the_same_place(&at(other));
    assert!(same("https://a.example", "https://a.example/"));
    assert!(same("https://a.example/", "https://a.example"));
    assert!(!same("https://a.example", "https://b.example"));
    assert!(!same("https://a.example/x", "https://a.example"));
}

#[test]
fn spec_awsdep_023_the_stack_takes_what_the_published_spelling_takes() {
    let spelled = read(include_str!(
        "../../../protocol/defaults/company-sign-in.json"
    ));
    let stack = read(include_str!(
        "../../../deploy/aws/cdk/template/nessa.template.json"
    ));
    for (name, parameter) in [
        ("issuer", "IdentityIssuer"),
        ("clientId", "IdentityClientId"),
        ("enterpriseName", "EnterpriseName"),
    ] {
        let spelling = &spelled[name];
        let taken = &stack["Parameters"][parameter];
        let pattern = spelling["pattern"].as_str().unwrap();
        assert_eq!(taken["AllowedPattern"], format!("^({pattern})?$"));
        assert_eq!(taken["MaxLength"], spelling["maxLength"]);
    }
}
