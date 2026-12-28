use nessa_aws_setup::domain::{is_client_id, is_issuer, same_issuer};

fn stack_takes(parameter: &str, text: &str) -> bool {
    let file: serde_json::Value = serde_json::from_str(include_str!(
        "../../../deploy/aws/cdk/template/nessa.template.json"
    ))
    .unwrap();
    let rule = &file["Parameters"][parameter];
    let pattern = regex::Regex::new(rule["AllowedPattern"].as_str().unwrap()).unwrap();
    text.is_empty()
        || (pattern.is_match(text) && text.len() as u64 <= rule["MaxLength"].as_u64().unwrap())
}

#[test]
fn spec_awsdep_023_what_an_address_and_a_client_id_may_be() {
    for issuer in [
        "https://acme.okta.com",
        "https://login.microsoftonline.com/9f1c/v2.0",
        "https://acme.eu.auth0.com/",
        "https://id.example.com:8443/realms/a_b~c",
    ] {
        assert!(is_issuer(issuer), "{issuer}");
        assert!(stack_takes("IdentityIssuer", issuer), "{issuer}");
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
        "https://user@acme.okta.com",
        "https://acme okta.com",
        long.as_str(),
    ] {
        assert!(!is_issuer(issuer), "{issuer}");
        assert_eq!(
            stack_takes("IdentityIssuer", issuer),
            issuer.is_empty(),
            "{issuer}"
        );
    }
    for id in ["0oa1b2c3", "api://nessa.app@acme"] {
        assert!(is_client_id(id), "{id}");
        assert!(stack_takes("IdentityClientId", id), "{id}");
    }
    for id in ["", "with space", "quote'", &"a".repeat(257)] {
        assert!(!is_client_id(id), "{id}");
        assert_eq!(stack_takes("IdentityClientId", id), id.is_empty(), "{id}");
    }
}

#[test]
fn spec_awsdep_023_only_a_last_slash_may_differ() {
    assert!(same_issuer("https://a.example", "https://a.example/"));
    assert!(same_issuer("https://a.example/", "https://a.example"));
    assert!(!same_issuer("https://a.example", "https://b.example"));
    assert!(!same_issuer("https://a.example/x", "https://a.example"));
}
