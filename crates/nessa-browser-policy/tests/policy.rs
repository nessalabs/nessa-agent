use nessa_browser_policy::{
    decode_policy, encode_policy, AgentAccess, Allowlist, BrowserAccess, BrowserPolicy, CaBundle,
    CaCertificate, CertificateFault, DocumentError, OrgName, PatternFault, PolicyRevision,
    PolicySource, ProxyConfig, ProxyScheme, MAX_CA_CERTIFICATES, MAX_CERTIFICATE_PEM_BYTES,
};
use nessa_host_pattern::{HostPattern, MAX_PATTERNS};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose};

fn local_json(body: &str) -> String {
    format!(
        r#"{{"agentAccess":"off","allowlist":["ok.example"],"revision":1,"source":{{"kind":"local"}}{body}}}"#
    )
}

fn ca_pem(name: &str) -> String {
    let key = KeyPair::generate().expect("key");
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.self_signed(&key).expect("certificate").pem()
}

fn leaf_pem() -> String {
    let key = KeyPair::generate().expect("key");
    CertificateParams::new(vec!["leaf.example".to_owned()])
        .expect("params")
        .self_signed(&key)
        .expect("certificate")
        .pem()
}

fn allowlist(texts: &[&str]) -> Allowlist {
    Allowlist::try_from_patterns(
        texts
            .iter()
            .copied()
            .map(|text| HostPattern::parse(text).expect(text)),
    )
    .expect("allowlist")
}

fn policy(
    revision: u64,
    source: PolicySource,
    allow: Allowlist,
    proxy: Option<ProxyConfig>,
    certificates: CaBundle,
    access: AgentAccess,
) -> BrowserPolicy {
    BrowserPolicy::new(
        PolicyRevision::new(revision),
        source,
        allow,
        proxy,
        certificates,
        access,
        BrowserAccess::Full,
    )
}

fn http_proxy(host: &str, port: u16) -> ProxyConfig {
    ProxyConfig::new(
        ProxyScheme::Http,
        nessa_host_pattern::EndpointHost::parse(host).expect(host),
        port,
    )
    .expect("proxy")
}

fn assert_wry_host(host: &str, port: u16) {
    assert!(!host.is_empty(), "wry host is empty");
    assert!(!host.contains('\0'), "{host}");
    assert!(!host.contains('['), "{host}");
    assert!(!host.contains(']'), "{host}");
    assert!(!host.chars().any(char::is_whitespace), "{host}");
    let rendered = port.to_string();
    assert!(!rendered.starts_with('0'), "{rendered}");
}

#[test]
fn spec_bropol_001_proxy_endpoint() {
    let cases = [
        (
            r#"{"host":"127.0.0.1","kind":"http","port":8080}"#,
            "127.0.0.1",
            8080u16,
            "127.0.0.1:8080",
        ),
        (
            r#"{"host":"proxy.example","kind":"socks5","port":1080}"#,
            "proxy.example",
            1080,
            "proxy.example:1080",
        ),
        (
            r#"{"host":"[::1]","kind":"http","port":8080}"#,
            "::1",
            8080,
            "[::1]:8080",
        ),
        (
            r#"{"host":"::ffff:127.0.0.1","kind":"http","port":9}"#,
            "127.0.0.1",
            9,
            "127.0.0.1:9",
        ),
        (
            r#"{"host":"localhost","kind":"http","port":1}"#,
            "localhost",
            1,
            "localhost:1",
        ),
        (
            r#"{"host":"Bücher.example","kind":"socks5","port":65535}"#,
            "xn--bcher-kva.example",
            65535,
            "xn--bcher-kva.example:65535",
        ),
    ];
    for (proxy, host, port, authority) in cases {
        let text = local_json(&format!(",\"proxy\":{proxy}"));
        let decoded = decode_policy(&text).expect(&text);
        let endpoint = decoded.policy().proxy().expect("proxy");
        assert_eq!(endpoint.wry_host(), host);
        assert_eq!(endpoint.port(), port);
        assert_eq!(endpoint.url_authority(), authority);
        assert_wry_host(&endpoint.wry_host(), endpoint.port());
        assert!(decoded.dropped_allowlist().is_empty());
    }

    let direct = http_proxy("[2001:db8::1]", 443);
    assert_eq!(direct.wry_host(), "2001:db8::1");
    assert_eq!(direct.url_authority(), "[2001:db8::1]:443");
    assert_wry_host(&direct.wry_host(), direct.port());
    assert!(ProxyConfig::new(
        ProxyScheme::Http,
        nessa_host_pattern::EndpointHost::parse("proxy.example").unwrap(),
        0,
    )
    .is_err());

    let rejected = [
        r#"{"host":"","kind":"http","port":8080}"#,
        r#"{"host":"proxy\u0000.example","kind":"http","port":8080}"#,
        r#"{"host":"user:s3cret-token@proxy.example","kind":"http","port":8080}"#,
        r#"{"host":"*.corp.example","kind":"http","port":8080}"#,
        r#"{"host":"proxy example","kind":"http","port":8080}"#,
        r#"{"host":"http://proxy.example","kind":"http","port":8080}"#,
        r#"{"host":"proxy.example/path","kind":"http","port":8080}"#,
        r#"{"kind":"http","host":"proxy.example"}"#,
        r#"{"host":"proxy.example","kind":"https","port":8080}"#,
        r#"{"host":"proxy.example","kind":"socks","port":8080}"#,
        r#"{"host":"proxy.example","kind":"http","port":"8080"}"#,
        r#"{"host":"proxy.example","kind":"http","port":65536}"#,
        r#"{"host":"proxy.example","kind":"http","port":-1}"#,
        r#"{"host":"proxy.example","kind":"http","port":0}"#,
        r#"{"host":"proxy.example","kind":"http","port":8080.0}"#,
    ];
    for proxy in rejected {
        let text = local_json(&format!(",\"proxy\":{proxy}"));
        let error = decode_policy(&text).expect_err(&text);
        assert_eq!(error, DocumentError::InvalidProxy, "{proxy}");
        assert!(!error.to_string().contains("s3cret-token"), "{error}");
        assert!(!format!("{error:?}").contains("s3cret-token"));
    }

    let absent = decode_policy(&local_json("")).unwrap();
    assert!(absent.policy().proxy().is_none());
    let explicit = decode_policy(&local_json(",\"proxy\":null")).unwrap();
    assert!(explicit.policy().proxy().is_none());
}

#[test]
fn spec_bropol_002_skip_entries() {
    let pem = ca_pem("kept");
    let leaf = leaf_pem();
    let secret = "-----BEGIN PRIVATE KEY-----\nSUPER-SECRET-KEY\n-----END PRIVATE KEY-----\n";
    let text = format!(
        r#"{{"agentAccess":"local_gateway_only","allowlist":["ok.example","user:s3cret-token@evil.example","*.com",1],"caBundle":[{},{},{}],"revision":4,"source":{{"kind":"local"}}}}"#,
        serde_json::to_string(&pem).unwrap(),
        serde_json::to_string(&leaf).unwrap(),
        serde_json::to_string(secret).unwrap(),
    );
    let decoded = decode_policy(&text).expect("decoded");
    assert!(decoded.policy().allows("ok.example", 443));
    assert!(!decoded.policy().allows("evil.example", 443));
    assert_eq!(decoded.policy().allowlist().len(), 1);
    assert_eq!(decoded.policy().ca_bundle().len(), 1);
    assert_eq!(
        decoded.dropped_allowlist(),
        &[
            nessa_browser_policy::DroppedPattern {
                index: 1,
                fault: PatternFault::NotAPort,
            },
            nessa_browser_policy::DroppedPattern {
                index: 2,
                fault: PatternFault::TooBroad,
            },
            nessa_browser_policy::DroppedPattern {
                index: 3,
                fault: PatternFault::NotText,
            },
        ]
    );
    assert_eq!(
        decoded.dropped_certificates(),
        &[
            nessa_browser_policy::DroppedCertificate {
                index: 1,
                fault: CertificateFault::NotAnAuthority,
            },
            nessa_browser_policy::DroppedCertificate {
                index: 2,
                fault: CertificateFault::NotPem,
            },
        ]
    );
    let debug = format!("{decoded:?}");
    assert!(!debug.contains("s3cret-token"), "{debug}");
    assert!(!debug.contains("SUPER-SECRET-KEY"), "{debug}");
    assert!(!debug.contains("PRIVATE KEY"), "{debug}");

    let quoted = decode_policy(
        r#"{"agentAccess":"off","allowlist":["ok.example","quo\"te.example"],"revision":1,"source":{"kind":"local"}}"#,
    )
    .unwrap();
    assert!(quoted.policy().allows("ok.example", 80));
    assert_eq!(quoted.dropped_allowlist().len(), 1);
    assert_eq!(quoted.dropped_allowlist()[0].index, 1);
    assert_ne!(quoted.dropped_allowlist()[0].fault, PatternFault::NotText);

    let wrapped = format!("  \r\n{}\r\n", pem.replace('\n', "\r\n"));
    let again = CaCertificate::parse_pem(&pem).unwrap();
    let messy = CaCertificate::parse_pem(&wrapped).unwrap();
    assert_eq!(again.fingerprint(), messy.fingerprint());
    let left = policy(
        1,
        PolicySource::Local,
        allowlist(&["ok.example"]),
        None,
        CaBundle::try_from_certificates([again]).unwrap(),
        AgentAccess::Off,
    );
    let right = policy(
        1,
        PolicySource::Local,
        allowlist(&["ok.example"]),
        None,
        CaBundle::try_from_certificates([messy]).unwrap(),
        AgentAccess::Off,
    );
    assert!(!right.diff_from(&left).ca_bundle_changed());

    let duplicated = format!(
        r#"{{"agentAccess":"off","allowlist":[],"caBundle":[{},{}],"revision":1,"source":{{"kind":"local"}}}}"#,
        serde_json::to_string(&pem).unwrap(),
        serde_json::to_string(&pem).unwrap(),
    );
    let collapsed = decode_policy(&duplicated).unwrap();
    assert_eq!(collapsed.policy().ca_bundle().len(), 1);
    assert!(collapsed.dropped_certificates().is_empty());

    let many = serde_json::to_string(&pem).unwrap();
    let list = format!("[{}]", vec![many; 32].join(","));
    let capped = decode_policy(&format!(
        r#"{{"agentAccess":"off","allowlist":[],"caBundle":{list},"revision":1,"source":{{"kind":"local"}}}}"#
    ))
    .unwrap();
    assert_eq!(capped.policy().ca_bundle().len(), 1);
    let too_many = format!(
        "[{}]",
        vec![serde_json::to_string(&pem).unwrap(); 33].join(",")
    );
    assert_eq!(
        decode_policy(&format!(
            r#"{{"agentAccess":"off","allowlist":[],"caBundle":{too_many},"revision":1,"source":{{"kind":"local"}}}}"#
        ))
        .unwrap_err(),
        DocumentError::TooManyCertificates
    );
    assert_eq!(MAX_CA_CERTIFICATES, 32);

    let huge = "A".repeat(MAX_CERTIFICATE_PEM_BYTES + 1);
    let oversized = decode_policy(&format!(
        r#"{{"agentAccess":"off","allowlist":["ok.example"],"caBundle":[{}],"revision":1,"source":{{"kind":"local"}}}}"#,
        serde_json::to_string(&huge).unwrap(),
    ))
    .unwrap();
    assert!(oversized.policy().ca_bundle().is_empty());
    assert_eq!(
        oversized.dropped_certificates()[0].fault,
        CertificateFault::TooLarge
    );
    assert!(!format!("{oversized:?}").contains(&huge));
}

#[test]
fn spec_bropol_002_refuse_document() {
    assert_eq!(decode_policy("[]").unwrap_err(), DocumentError::NotAnObject);
    assert_eq!(decode_policy("1").unwrap_err(), DocumentError::NotAnObject);
    let duplicated = r#"{"agentAccess":"off","allowlist":[],"revision":1,"revision":2,"source":{"kind":"local"}}"#;
    assert_eq!(
        decode_policy(duplicated).unwrap_err(),
        DocumentError::DuplicateKey
    );
    let escaped = r#"{"agentAccess":"off","allowlist":[],"revision":1,"source":{"kind":"local"},"\u0072evision":2}"#;
    assert_eq!(
        decode_policy(escaped).unwrap_err(),
        DocumentError::DuplicateKey
    );
    let nested = r#"{"agentAccess":"off","allowlist":[],"proxy":{"host":"proxy.example","kind":"http","kind":"socks5","port":8080},"revision":1,"source":{"kind":"local"}}"#;
    assert_eq!(
        decode_policy(nested).unwrap_err(),
        DocumentError::DuplicateKey
    );
    let trailing = format!("{}{{}}", local_json(""));
    assert_eq!(
        decode_policy(&trailing).unwrap_err(),
        DocumentError::TrailingInput
    );
    let deep = format!("{}1{}", "{\"a\":".repeat(40), "}".repeat(40));
    assert_eq!(decode_policy(&deep).unwrap_err(), DocumentError::NotJson);
    assert_eq!(
        decode_policy(&local_json(",\"extra\":1")).unwrap_err(),
        DocumentError::UnknownField
    );
    assert_eq!(
        decode_policy(&local_json("").replace("\"off\"", "\"ON\"")).unwrap_err(),
        DocumentError::InvalidAgentAccess
    );
    for revision in ["1.5", "-1", "\"1\""] {
        let text = local_json("").replace("\"revision\":1", &format!("\"revision\":{revision}"));
        assert_eq!(
            decode_policy(&text).unwrap_err(),
            DocumentError::InvalidRevision,
            "{revision}"
        );
    }
    let with_name = local_json("").replace(
        r#""source":{"kind":"local"}"#,
        r#""source":{"kind":"local","orgName":"Acme"}"#,
    );
    assert_eq!(
        decode_policy(&with_name).unwrap_err(),
        DocumentError::InvalidSource
    );
    assert_eq!(
        decode_policy(&local_json("").replace(
            r#""source":{"kind":"local"}"#,
            r#""source":{"kind":"orgManaged"}"#,
        ))
        .unwrap_err(),
        DocumentError::InvalidSource
    );
    for name in ["", " Acme", "Acme "] {
        let encoded = serde_json::to_string(name).unwrap();
        let text = local_json("").replace(
            r#""source":{"kind":"local"}"#,
            &format!(r#""source":{{"kind":"orgManaged","orgName":{encoded}}}"#),
        );
        assert_eq!(
            decode_policy(&text).unwrap_err(),
            DocumentError::InvalidSource,
            "{name:?}"
        );
    }
    let no_list = local_json("").replace(r#","allowlist":["ok.example"]"#, "");
    assert_eq!(
        decode_policy(&no_list).unwrap_err(),
        DocumentError::MissingField
    );
    let no_bundle = decode_policy(&local_json("")).unwrap();
    assert!(no_bundle.policy().ca_bundle().is_empty());

    let hosts = (0..MAX_PATTERNS + 1)
        .map(|index| format!("h{index}.example"))
        .collect::<Vec<_>>();
    let encoded: Vec<String> = hosts.iter().map(|host| format!("\"{host}\"")).collect();
    let over = format!(
        r#"{{"agentAccess":"off","allowlist":[{}],"revision":1,"source":{{"kind":"local"}}}}"#,
        encoded.join(",")
    );
    assert_eq!(
        decode_policy(&over).unwrap_err(),
        DocumentError::TooManyAllowlistEntries
    );
    let under = format!(
        r#"{{"agentAccess":"off","allowlist":[{}],"revision":1,"source":{{"kind":"local"}}}}"#,
        encoded[..MAX_PATTERNS].join(",")
    );
    let capped = decode_policy(&under).unwrap();
    assert_eq!(capped.policy().allowlist().len(), MAX_PATTERNS);
    assert!(capped.policy().allows("h0.example", 443));
    assert!(capped.policy().allows("h255.example", 443));

    let secret_key = r#"{"s3cret-token":1,"s3cret-token":2,"agentAccess":"off","allowlist":[],"revision":1,"source":{"kind":"local"}}"#;
    let error = decode_policy(secret_key).unwrap_err();
    assert_eq!(error, DocumentError::DuplicateKey);
    assert!(!error.to_string().contains("s3cret-token"));
}

#[test]
fn spec_bropol_003_shrink_versus_proxy() {
    let wide = allowlist(&["*.corp.example"]);
    let narrow = allowlist(&["a.corp.example"]);
    let grown = allowlist(&["a.corp.example", "b.corp.example"]);
    let base = policy(
        1,
        PolicySource::Local,
        wide.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    assert!(base.allows("a.corp.example", 443));
    assert!(base.allows("b.corp.example", 9));
    assert!(!base.allows("evilcorp.example", 443));
    assert!(!base.allows("corp.example", 443));
    assert!(!empty_policy().allows("example.com", 443));

    let tightened = policy(
        2,
        PolicySource::Local,
        narrow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let shrink = tightened.diff_from(&base);
    assert!(tightened.is_shrink(&base));
    assert!(shrink.close_and_reopen());
    assert!(!shrink.close_apply_reopen());
    assert!(!shrink.proxy_changed());
    assert!(tightened.allows("a.corp.example", 443));
    assert!(!tightened.allows("b.corp.example", 443));

    let expanded = policy(
        2,
        PolicySource::Local,
        grown,
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let exact = policy(
        1,
        PolicySource::Local,
        narrow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let growth = expanded.diff_from(&exact);
    assert!(!growth.allowlist_shrunk());
    assert!(growth.allowlist_grew());
    assert!(!growth.close_and_reopen());

    let proxied = policy(
        2,
        PolicySource::Local,
        wide.clone(),
        Some(http_proxy("127.0.0.1", 8080)),
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let proxy_diff = proxied.diff_from(&base);
    assert!(!proxied.is_shrink(&base));
    assert!(!proxy_diff.close_and_reopen());
    assert!(proxy_diff.close_apply_reopen());
    assert!(proxy_diff.proxy_changed());

    let certificate = CaCertificate::parse_pem(&ca_pem("bundle")).unwrap();
    let with_ca = policy(
        2,
        PolicySource::Local,
        wide.clone(),
        None,
        CaBundle::try_from_certificates([certificate]).unwrap(),
        AgentAccess::Off,
    );
    let ca_diff = with_ca.diff_from(&base);
    assert!(ca_diff.ca_bundle_changed());
    assert!(ca_diff.close_apply_reopen());
    assert!(!ca_diff.close_and_reopen());

    let both = policy(
        3,
        PolicySource::Local,
        narrow,
        Some(http_proxy("127.0.0.1", 8080)),
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let both_diff = both.diff_from(&base);
    assert!(both_diff.close_and_reopen());
    assert!(both_diff.close_apply_reopen());

    let access = policy(
        2,
        PolicySource::Local,
        wide,
        None,
        CaBundle::empty(),
        AgentAccess::On,
    );
    let access_diff = access.diff_from(&base);
    assert!(access_diff.agent_access_changed());
    assert!(!access_diff.close_and_reopen());
    assert!(!access_diff.close_apply_reopen());
}

fn empty_policy() -> BrowserPolicy {
    policy(
        0,
        PolicySource::Local,
        allowlist(&[]),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    )
}

#[test]
fn spec_bropol_003_revision() {
    let allow = allowlist(&["ok.example"]);
    let first = policy(
        1,
        PolicySource::Local,
        allow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let second = policy(
        2,
        PolicySource::Local,
        allow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    assert!(second.revision_follows(&first));
    assert!(!first.revision_follows(&second));
    assert!(!first.revision_follows(&first));
    let org = PolicySource::OrgManaged {
        org_name: OrgName::new("Acme").unwrap(),
    };
    let other_case = PolicySource::OrgManaged {
        org_name: OrgName::new("acme").unwrap(),
    };
    let managed = policy(
        9,
        org.clone(),
        allow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::LocalGatewayOnly,
    );
    assert!(!managed.revision_follows(&first));
    let lower = policy(
        2,
        other_case,
        allow.clone(),
        None,
        CaBundle::empty(),
        AgentAccess::Off,
    );
    let upper = policy(1, org, allow, None, CaBundle::empty(), AgentAccess::Off);
    assert!(!lower.revision_follows(&upper));
    assert!(managed.diff_from(&first).source_changed());
    assert!(!managed.diff_from(&first).revision_advanced());

    for revision in [0u64, u64::MAX] {
        let text = format!(
            r#"{{"agentAccess":"on","allowlist":["ok.example"],"caBundle":[],"proxy":null,"revision":{revision},"source":{{"kind":"local"}}}}"#
        );
        let decoded = decode_policy(&text).unwrap();
        assert!(decoded.dropped_allowlist().is_empty());
        assert_eq!(decoded.policy().revision().get(), revision);
        let again = decode_policy(&encode_policy(decoded.policy())).unwrap();
        assert_eq!(again.policy(), decoded.policy());
        assert!(again.dropped_allowlist().is_empty());
        assert!(again.dropped_certificates().is_empty());
    }

    let certificate = CaCertificate::parse_pem(&ca_pem("round")).unwrap();
    let original = policy(
        7,
        PolicySource::OrgManaged {
            org_name: OrgName::new("Acme").unwrap(),
        },
        allowlist(&["*.corp.example", "A.Example."]),
        Some(http_proxy("[::1]", 8080)),
        CaBundle::try_from_certificates([certificate]).unwrap(),
        AgentAccess::LocalGatewayOnly,
    );
    let encoded = encode_policy(&original);
    let decoded = decode_policy(&encoded).unwrap();
    assert!(decoded.dropped_allowlist().is_empty());
    assert!(decoded.dropped_certificates().is_empty());
    assert_eq!(decoded.policy(), &original);
    assert_eq!(
        decoded.policy().proxy().unwrap().url_authority(),
        "[::1]:8080"
    );
    assert_eq!(decoded.policy().proxy().unwrap().wry_host(), "::1");
}
