use nessa_browser_policy::{
    audit_record, commit_tls, decide_tls, decode_enterprise_auth, encode_tls_audit, extra_ca_pem,
    hook_answer, kerberos_plan, passkey_support, wire_action, Allowlist, BrowserPolicy, CaBundle,
    CaCertificate, DesktopOs, EnterpriseAuth, EnterpriseFault, Fingerprint, HookAnswer,
    PasskeySupport, PolicyRevision, PolicySource, SubjectName, TlsAction, TlsCause, TlsChallenge,
    TlsContext, TlsKind, WireAction, MAX_CLIENT_CERTIFICATES, MAX_KERBEROS_HOSTS,
    PASSKEY_FALLBACK_MESSAGE,
};
use nessa_host_pattern::{EndpointHost, HostPattern};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose};

const PASSWORD: &str = "s3cret-passphrase";
const PRIVATE_KEY: &str = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQ==\n-----END PRIVATE KEY-----";

fn fingerprint(byte: u8) -> Fingerprint {
    let mut hex = String::new();
    for _ in 0..32 {
        hex.push_str(&format!("{byte:02x}"));
    }
    Fingerprint::parse_hex(&hex).expect("fingerprint")
}

fn ca_pem(name: &str) -> String {
    let key = KeyPair::generate().expect("key");
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.self_signed(&key).expect("certificate").pem()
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

fn policy(hosts: &[&str], bundle: CaBundle) -> BrowserPolicy {
    BrowserPolicy::new(
        PolicyRevision::new(1),
        PolicySource::Local,
        allowlist(hosts),
        None,
        bundle,
        nessa_browser_policy::AgentAccess::Off,
        nessa_browser_policy::BrowserAccess::Full,
    )
}

fn bundle_with_ca() -> CaBundle {
    let certificate = CaCertificate::parse_pem(&ca_pem("Enterprise CA")).expect("ca");
    CaBundle::try_from_certificates([certificate]).expect("bundle")
}

fn challenge(host: &str, port: u16, proxy: bool, kind: TlsKind) -> TlsChallenge {
    TlsChallenge {
        host: host.to_string(),
        port,
        proxy,
        kind,
    }
}

fn server(host: &str, port: u16, proxy: bool) -> TlsChallenge {
    challenge(host, port, proxy, TlsKind::ServerTrust)
}

fn client(
    host: &str,
    port: u16,
    proxy: bool,
    issuers: &[&str],
    available: &[Fingerprint],
) -> TlsChallenge {
    challenge(
        host,
        port,
        proxy,
        TlsKind::ClientCertificate {
            acceptable_issuers: issuers.iter().map(|issuer| (*issuer).to_string()).collect(),
            available: available.iter().copied().map(Some).collect(),
        },
    )
}

fn offer(
    hosts: &[&str],
    subject: &str,
    issuer: Option<&str>,
    byte: u8,
    ready: bool,
) -> nessa_browser_policy::ClientOffer {
    let patterns = hosts
        .iter()
        .copied()
        .map(|text| HostPattern::parse(text).expect(text))
        .collect::<Vec<_>>();
    nessa_browser_policy::ClientOffer::new(
        nessa_host_pattern::PatternSet::new(patterns).expect("hosts"),
        SubjectName::parse(subject).expect("subject"),
        issuer.map(|issuer| SubjectName::parse(issuer).expect("issuer")),
        fingerprint(byte),
        ready,
    )
    .expect("offer")
}

fn auth(offers: Vec<nessa_browser_policy::ClientOffer>) -> EnterpriseAuth {
    EnterpriseAuth::try_from_offers(offers).expect("auth")
}

#[test]
fn spec_brent_001_unrelated_host() {
    let bundle = bundle_with_ca();
    let loaded = policy(&["vpn.example"], bundle.clone());
    let enterprise = EnterpriseAuth::empty();
    let context = TlsContext {
        policy: Some(&loaded),
        auth: &enterprise,
        pkcs12_presented: false,
    };
    let trusted = decide_tls(&server("vpn.example", 443, false), &context);
    assert_eq!(trusted.action(), TlsAction::TrustExtraCa);
    assert_eq!(
        hook_answer(&trusted),
        HookAnswer::Trust,
        "the hook trusts only the allowlisted host"
    );
    let unrelated = decide_tls(&server("other.example", 443, false), &context);
    assert_eq!(unrelated.action(), TlsAction::PerformDefault);
    assert_eq!(hook_answer(&unrelated), HookAnswer::Unsupported);
    assert_eq!(
        decide_tls(&server("vpn.example", 443, true), &context).action(),
        TlsAction::PerformDefault
    );
    assert_eq!(
        decide_tls(&server("vpn.example", 0, false), &context).action(),
        TlsAction::PerformDefault
    );
    assert_eq!(
        decide_tls(&server("", 443, false), &context).action(),
        TlsAction::PerformDefault
    );
    assert_eq!(
        decide_tls(&server("vpn.example\0.example", 443, false), &context).action(),
        TlsAction::PerformDefault
    );
    let pem = extra_ca_pem(&bundle);
    assert!(pem.contains("BEGIN CERTIFICATE"));
    assert!(!pem.contains("PRIVATE KEY"));
    assert!(!pem.contains(PASSWORD));
}

#[test]
fn prop_brent_001_trust_is_allowlist() {
    let hosts = [
        "a.example",
        "b.example",
        "evil.example",
        "",
        "a.example\0",
        "[a.example]",
    ];
    let ports = [0_u16, 443];
    let bundle = bundle_with_ca();
    let empty = CaBundle::empty();
    let loaded = policy(&["a.example"], bundle.clone());
    let enterprise = EnterpriseAuth::empty();
    for host in hosts {
        for port in ports {
            for proxy in [false, true] {
                for with_ca in [false, true] {
                    let policy = if with_ca {
                        policy(&["a.example"], bundle.clone())
                    } else {
                        policy(&["a.example"], empty.clone())
                    };
                    let context = TlsContext {
                        policy: Some(&policy),
                        auth: &enterprise,
                        pkcs12_presented: false,
                    };
                    let decision = decide_tls(&server(host, port, proxy), &context);
                    let key = match host.strip_prefix('[') {
                        Some(rest) => rest.strip_suffix(']').unwrap_or(host),
                        None => host,
                    };
                    let parsed = key.len() <= 253 && EndpointHost::parse(key).is_ok();
                    let expect =
                        !proxy && port != 0 && parsed && with_ca && loaded.allows(key, port);
                    assert_eq!(
                        decision.action() == TlsAction::TrustExtraCa,
                        expect,
                        "host {host} port {port} proxy {proxy} ca {with_ca}"
                    );
                    if !expect {
                        assert_ne!(decision.action(), TlsAction::TrustExtraCa);
                        assert_ne!(hook_answer(&decision), HookAnswer::Trust);
                    }
                }
            }
        }
    }
}

#[test]
fn spec_brent_002_mtls_custom_ca() {
    let ready = offer(
        &["vpn.example"],
        "CN=alice",
        Some("CN=Enterprise CA"),
        1,
        true,
    );
    let other = offer(
        &["other.example"],
        "CN=bob",
        Some("CN=Enterprise CA"),
        2,
        true,
    );
    let enterprise = auth(vec![ready, other]);
    let loaded = policy(&["vpn.example", "other.example"], bundle_with_ca());
    let context = TlsContext {
        policy: Some(&loaded),
        auth: &enterprise,
        pkcs12_presented: false,
    };
    let presented = decide_tls(&client("vpn.example", 443, false, &[], &[]), &context);
    assert_eq!(presented.action(), TlsAction::Present(fingerprint(1)));
    assert_eq!(
        hook_answer(&presented),
        HookAnswer::Select(SubjectName::parse("CN=alice").expect("subject"))
    );
    assert_eq!(
        decide_tls(&client("other.example", 443, false, &[], &[]), &context).action(),
        TlsAction::Present(fingerprint(2))
    );
    assert_eq!(
        decide_tls(&client("vpn.example", 443, true, &[], &[]), &context).action(),
        TlsAction::Cancel
    );
    // V-16: even when a ClientOffer matches the host, a denying browser policy must cancel.
    let denied_policy = policy(&["allowed-only.example"], bundle_with_ca());
    let denied_context = TlsContext {
        policy: Some(&denied_policy),
        auth: &enterprise,
        pkcs12_presented: false,
    };
    let denied = decide_tls(&client("vpn.example", 443, false, &[], &[]), &denied_context);
    assert_eq!(denied.action(), TlsAction::Cancel);
    assert_eq!(denied.cause(), TlsCause::HostNotAllowed);
    assert_eq!(
        decide_tls(
            &client("vpn.example", 443, false, &["CN=Other"], &[]),
            &context
        )
        .action(),
        TlsAction::Cancel
    );
    let listed = fingerprint(1);
    let selected = decide_tls(
        &client("vpn.example", 443, false, &[], &[fingerprint(9), listed]),
        &context,
    );
    assert_eq!(selected.action(), TlsAction::SelectAvailable(1));
    assert_eq!(wire_action(selected.action()), WireAction::Select(1));
    let holed = challenge(
        "vpn.example",
        443,
        false,
        TlsKind::ClientCertificate {
            acceptable_issuers: Vec::new(),
            available: vec![None, Some(listed)],
        },
    );
    assert_eq!(
        decide_tls(&holed, &context).action(),
        TlsAction::SelectAvailable(1)
    );
    assert_eq!(
        wire_action(TlsAction::SelectAvailable(40)),
        WireAction::Cancel
    );

    let missing = auth(vec![offer(&["vpn.example"], "CN=alice", None, 1, false)]);
    let missing_context = TlsContext {
        policy: Some(&loaded),
        auth: &missing,
        pkcs12_presented: false,
    };
    assert_eq!(
        decide_tls(
            &client("vpn.example", 443, false, &[], &[]),
            &missing_context
        )
        .action(),
        TlsAction::Cancel
    );

    let both = auth(vec![
        offer(&["vpn.example"], "CN=alice", None, 1, true),
        offer(&["vpn.example"], "CN=bob", None, 2, true),
    ]);
    let both_context = TlsContext {
        policy: Some(&loaded),
        auth: &both,
        pkcs12_presented: false,
    };
    assert_eq!(
        decide_tls(&client("vpn.example", 443, false, &[], &[]), &both_context).action(),
        TlsAction::Cancel
    );

    let denied = policy(&["other.example"], CaBundle::empty());
    let denied_context = TlsContext {
        policy: Some(&denied),
        auth: &EnterpriseAuth::empty(),
        pkcs12_presented: false,
    };
    assert_eq!(
        decide_tls(
            &client("vpn.example", 443, false, &[], &[]),
            &denied_context
        )
        .action(),
        TlsAction::Cancel
    );
    let open = TlsContext {
        policy: None,
        auth: &EnterpriseAuth::empty(),
        pkcs12_presented: false,
    };
    assert_eq!(
        decide_tls(&client("vpn.example", 443, false, &[], &[]), &open).action(),
        TlsAction::PerformDefault
    );
    let held = TlsContext {
        policy: None,
        auth: &EnterpriseAuth::empty(),
        pkcs12_presented: true,
    };
    let held_decision = decide_tls(&client("other.example", 443, false, &[], &[]), &held);
    assert_eq!(held_decision.action(), TlsAction::Cancel);
    assert_eq!(held_decision.cause(), TlsCause::Pkcs12Installed);
}

#[test]
fn spec_brent_003_unreadable_config() {
    let cases = [
        "".to_string(),
        "{".to_string(),
        "[]".to_string(),
        r#"{"clientCertificates":[],"clientCertificates":[]}"#.to_string(),
        format!(r#"{{"password":"{PASSWORD}","clientCertificates":[]}}"#),
        format!(r#"{{"trustAll":true,"privateKey":"{PRIVATE_KEY}"}}"#),
    ];
    for text in cases {
        let decoded = decode_enterprise_auth(&text);
        assert!(decoded.auth().offers().is_empty(), "{text}");
        assert!(decoded.kerberos().is_empty(), "{text}");
        let rendered = format!(
            "{decoded:?}{}",
            decoded
                .faults()
                .iter()
                .map(|fault| fault.to_string())
                .collect::<String>()
        );
        assert!(!rendered.contains(PASSWORD), "{text}");
        assert!(!rendered.contains("PRIVATE KEY"), "{text}");
        assert!(!rendered.contains("BEGIN"), "{text}");
    }

    let mixed = serde_json::json!({
        "clientCertificates": [
            {
                "hosts": ["vpn.example"],
                "subject": "CN=alice",
                "fingerprint": fingerprint(4).hex(),
            },
            {
                "hosts": ["vpn.example"],
                "subject": "CN=alice",
                "fingerprint": fingerprint(4).hex(),
                "pkcs12": PASSWORD,
                "privateKey": PRIVATE_KEY,
            }
        ],
        "kerberosHosts": ["intranet.example", "*"],
    })
    .to_string();
    let decoded = decode_enterprise_auth(&mixed);
    assert_eq!(decoded.auth().offers().len(), 1);
    assert!(decoded.auth().offers()[0]
        .hosts()
        .matches("vpn.example", 443));
    assert!(!decoded.auth().offers()[0].material_ready());
    assert!(decoded
        .faults()
        .contains(&EnterpriseFault::CertificateMaterial { index: 1 }));
    assert_eq!(
        decoded.kerberos(),
        &[HostPattern::parse("intranet.example").expect("host")]
    );
    let rendered = format!("{decoded:?}");
    assert!(!rendered.contains(PASSWORD));
    assert!(!rendered.contains("PRIVATE KEY"));

    let mut certs = Vec::new();
    for _ in 0..=MAX_CLIENT_CERTIFICATES {
        certs.push("{}".to_string());
    }
    let too_many_certs = format!(r#"{{"clientCertificates":[{}]}}"#, certs.join(","));
    let decoded = decode_enterprise_auth(&too_many_certs);
    assert!(decoded.auth().offers().is_empty());
    assert!(decoded
        .faults()
        .contains(&EnterpriseFault::TooManyCertificates));

    let mut kerberos = Vec::new();
    for index in 0..=MAX_KERBEROS_HOSTS {
        kerberos.push(format!("\"h{index}.example\""));
    }
    let decoded =
        decode_enterprise_auth(&format!(r#"{{"kerberosHosts":[{}]}}"#, kerberos.join(",")));
    assert!(decoded.kerberos().is_empty());
    assert!(decoded
        .faults()
        .contains(&EnterpriseFault::TooManyKerberosHosts));
}

#[test]
fn spec_brent_004_kerberos_from_policy() {
    let configured = [
        HostPattern::parse("vpn.example").expect("vpn"),
        HostPattern::parse("other.example").expect("other"),
        HostPattern::parse("*.corp.example").expect("wild"),
    ];
    let allow = allowlist(&["vpn.example"]);
    let plan = kerberos_plan(&configured, Some(&allow));
    let hosts: Vec<String> = plan.hosts().iter().map(|host| host.to_string()).collect();
    assert_eq!(hosts, vec!["vpn.example".to_string()]);
    assert!(!hosts
        .iter()
        .any(|host| host == "other.example" || host == "*.corp.example"));
    let argument = plan.windows_argument().expect("argument");
    assert_eq!(argument, "--auth-server-allowlist=vpn.example");
    assert!(!argument.contains("--disable"));
    assert!(!argument.contains("WebAuthentication"));
    assert_ne!(argument, "*");
    assert!(plan
        .hosts()
        .iter()
        .all(|host| allow.iter().any(|allowed| allowed.covers(host))));

    let covered = kerberos_plan(
        &[HostPattern::parse("*.corp.example").expect("wild")],
        Some(&allowlist(&["*.corp.example"])),
    );
    assert_eq!(
        covered.windows_argument(),
        Some("--auth-server-allowlist=*.corp.example")
    );
    assert!(
        covered
            .windows_argument()
            .unwrap()
            .split('=')
            .nth(1)
            .unwrap()
            != "*"
    );

    let none = kerberos_plan(&configured, None);
    assert!(none.hosts().is_empty());
    assert_eq!(none.windows_argument(), None);
}

#[test]
fn spec_brent_005_passkey_fallback() {
    assert_eq!(
        PASSKEY_FALLBACK_MESSAGE,
        "Passkeys aren't available in this build. Open in your browser"
    );
    assert_eq!(
        passkey_support(DesktopOs::Macos, false),
        PasskeySupport::Fallback
    );
    assert_eq!(
        passkey_support(DesktopOs::Linux, false),
        PasskeySupport::Fallback
    );
    assert_eq!(
        passkey_support(DesktopOs::Other, true),
        PasskeySupport::Fallback
    );
    assert_eq!(
        passkey_support(DesktopOs::Macos, true),
        PasskeySupport::Platform
    );
    assert_eq!(
        passkey_support(DesktopOs::Windows, false),
        PasskeySupport::Platform
    );
    assert_eq!(
        passkey_support(DesktopOs::Windows, true),
        PasskeySupport::Platform
    );
}

#[test]
fn spec_brent_006_audit_downgrade() {
    let enterprise = auth(vec![offer(&["vpn.example"], "CN=alice", None, 1, true)]);
    let loaded = policy(&["vpn.example"], bundle_with_ca());
    let context = TlsContext {
        policy: Some(&loaded),
        auth: &enterprise,
        pkcs12_presented: false,
    };
    let present = decide_tls(&client("vpn.example", 443, false, &[], &[]), &context);
    assert_eq!(commit_tls(present.action(), false), TlsAction::Cancel);
    assert_eq!(commit_tls(present.action(), true), present.action());
    let trust = decide_tls(&server("vpn.example", 443, false), &context);
    assert_eq!(commit_tls(trust.action(), false), TlsAction::PerformDefault);
    assert_eq!(commit_tls(TlsAction::Cancel, false), TlsAction::Cancel);
    assert_eq!(
        commit_tls(TlsAction::PerformDefault, false),
        TlsAction::PerformDefault
    );

    let leaked = challenge(PRIVATE_KEY, 443, false, TlsKind::ServerTrust);
    let decision = decide_tls(&leaked, &context);
    let record = audit_record(&leaked, &decision, commit_tls(decision.action(), false));
    assert_eq!(record.host(), "unscoped");
    let encoded = encode_tls_audit(&record);
    assert!(!encoded.contains("PRIVATE"));
    assert!(!encoded.contains(PASSWORD));
    assert!(!encoded.contains("BEGIN"));
    assert!(!encoded.contains("pkcs12"));
    assert!(!encoded.contains("password"));
    let value: serde_json::Value = serde_json::from_str(&encoded).expect("json");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "action",
            "cause",
            "host",
            "initiator",
            "kind",
            "port",
            "proxy"
        ]
    );
    assert_eq!(record.initiator(), "webview");
}
