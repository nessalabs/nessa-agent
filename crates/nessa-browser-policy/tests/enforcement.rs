use std::io;

use nessa_browser_contracts::page::ConcreteHost;
use nessa_browser_contracts::policy::{AgentAccessMode, BrowserPolicyProvider, ManagedBy};
use nessa_browser_policy::{
    apply_file, blocked_document, blocked_page_url, install_document, Cause, EnforcementGate,
    InstallFault, Surface, BLOCKED_DOWNLOAD, BLOCKED_SITE, BLOCKED_WINDOW,
};
use nessa_host_pattern::HostPattern;

fn document(revision: u64, access: &str, allow: &str, source: &str) -> String {
    format!(
        r#"{{"agentAccess":"off","allowlist":[{allow}],"browserAccess":"{access}","revision":{revision},"source":{source}}}"#
    )
}

fn local(revision: u64, access: &str, allow: &str) -> String {
    document(revision, access, allow, r#"{"kind":"local"}"#)
}

fn publish(gate: &mut EnforcementGate, text: &str) {
    install_document(gate, text).expect(text);
}

fn host(name: &str, port: u16) -> ConcreteHost {
    ConcreteHost::new(name, port).expect(name)
}

#[test]
fn prop_benf_001_finite_hosts() {
    let patterns = [
        "ok.example",
        "*.corp.example",
        "ok.example:443",
        "192.0.2.1",
        "localhost",
    ];
    let urls = [
        "https://ok.example/",
        "https://ok.example:443/",
        "https://ok.example:8443/",
        "http://ok.example/",
        "https://OK.Example./",
        "https://a.corp.example/",
        "https://corp.example/",
        "https://evilcorp.example/",
        "https://192.0.2.1/",
        "https://192.0.2.2/",
        "https://localhost/",
        "https://evil.localhost/",
        "https://127.0.0.1/",
        "https://user:password@ok.example/",
        "javascript:alert(1)",
        "file:///tmp/x",
        "https://ok.example.evil.com/",
    ];
    for pattern in patterns {
        let mut gate = EnforcementGate::open();
        publish(&mut gate, &local(1, "full", &format!("\"{pattern}\"")));
        let parsed = HostPattern::parse(pattern).unwrap();
        for url in urls {
            let decision = gate.navigation_allowed(Surface::Navigate, url);
            let expected = expected_navigation(pattern, &parsed, url);
            assert_eq!(decision.allowed(), expected, "{pattern} {url}");
            let frame = gate.navigation_allowed(Surface::Frame, url);
            assert_eq!(frame.allowed(), expected, "frame {pattern} {url}");
        }
    }
}

fn expected_navigation(text: &str, pattern: &HostPattern, url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let Some(port) = parsed.port_or_known_default() else {
        return false;
    };
    let _ = text;
    pattern.matches(host, port)
}

#[test]
fn spec_benf_002_names_and_redirects() {
    let mut gate = EnforcementGate::open();
    publish(
        &mut gate,
        &local(
            3,
            "full",
            r#""Bücher.example","192.0.2.1","localhost","*.corp.example","*.localhost""#,
        ),
    );
    assert!(gate.allows(&host("xn--bcher-kva.example", 443)));
    for url in [
        "https://bücher.example/a",
        "https://xn--bcher-kva.example/a",
        "https://Bücher.example./a",
        "http://192.0.2.1/a",
        "http://[::ffff:192.0.2.1]/a",
        "https://localhost/",
        "https://LOCALHOST./",
        "https://a.corp.example/redirect",
    ] {
        assert!(
            gate.navigation_allowed(Surface::Navigate, url).allowed(),
            "{url}"
        );
    }
    for url in [
        "https://evil.localhost/",
        "https://localhost.evil.com/",
        "https://127.0.0.1/",
        "https://corp.example/",
        "https://evilcorp.example/",
        "https://192.0.2.2/",
        "https://[2001:db8::1]/",
        "https://user:s3cret-token@bücher.example/",
        "https://ok.example/",
        "data:text/html,hi",
    ] {
        assert!(
            !gate.navigation_allowed(Surface::Navigate, url).allowed(),
            "{url}"
        );
    }
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://a.corp.example/start")
        .allowed());
    let landed = gate.navigation_allowed(Surface::Navigate, "https://evil.localhost/landed");
    assert!(!landed.allowed());
    assert_eq!(landed.message(), BLOCKED_SITE);
    assert!(gate
        .navigation_allowed(Surface::Frame, "https://localhost/")
        .allowed());
    assert!(!gate
        .navigation_allowed(Surface::Frame, "https://evil.localhost/frame")
        .allowed());
    assert!(!gate
        .navigation_allowed(Surface::Popup, "https://evil.localhost/")
        .allowed());
    let secret = gate.navigation_allowed(
        Surface::Navigate,
        "https://user:s3cret-token@localhost/path?s3cret-token=1",
    );
    assert!(!secret.allowed());
    let rendered = format!("{:?}", gate.history());
    assert!(!rendered.contains("s3cret-token"));
}

#[test]
fn spec_benf_002_encoded_hosts() {
    let mut gate = EnforcementGate::open();
    publish(&mut gate, &local(1, "full", "\"ok.example\",\"127.0.0.1\""));
    for url in [
        "https://ok.example%2eevil.com/",
        "https://ok.example%00.evil.com/",
        "https://ok.example%2f.evil.com/",
        "https://ok.example%40evil.com/",
        "https://ok.example:443@evil.com/",
        "https://evil.com#@ok.example/",
        "https://evil.com?next=@ok.example",
        "https://ok.example.evil.com/",
        "http://127.0.0.1.example/",
        "http://[::ffff:127.0.0.2]/",
        "http://2130706434/",
        "https://ok.example%23.evil.com/",
        "https://ok%2eexample.evil.com/",
    ] {
        assert!(
            !gate.navigation_allowed(Surface::Navigate, url).allowed(),
            "{url}"
        );
    }
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok.example%2e/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok%2eexample/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "http://127.0.0.1/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "http://2130706433/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "http://0x7f000001/")
        .allowed());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "http://[::ffff:127.0.0.1]/")
        .allowed());
}

#[test]
fn spec_benf_002_download_redirect_is_its_own_host() {
    let mut gate = EnforcementGate::open();
    publish(&mut gate, &local(1, "full", r#""ok.example""#));
    let first = gate.navigation_allowed(Surface::Download, "https://ok.example/bounce");
    assert!(first.allowed());
    let landed = gate.navigation_allowed(
        Surface::Download,
        "https://evil.example/secret.pdf?token=s3cret-token",
    );
    assert!(!landed.allowed());
    assert_eq!(landed.message(), BLOCKED_DOWNLOAD);
    assert_eq!(
        gate.history().last().map(|record| record.cause()),
        Some(Cause::Host)
    );
    let rendered = format!("{:?}", gate.history());
    assert!(!rendered.contains("s3cret-token"));
    assert!(!rendered.contains("secret.pdf"));
}

#[test]
fn spec_benf_003_access_modes() {
    let allow = r#""ok.example""#;
    let mut off = EnforcementGate::open();
    publish(&mut off, &local(1, "off", allow));
    assert!(!off.allows(&host("ok.example", 443)));
    for surface in [
        Surface::Navigate,
        Surface::Frame,
        Surface::Popup,
        Surface::Download,
    ] {
        assert!(!off
            .navigation_allowed(surface, "https://ok.example/")
            .allowed());
    }

    let mut reading = EnforcementGate::open();
    publish(&mut reading, &local(1, "read_only", allow));
    assert!(reading.allows(&host("ok.example", 443)));
    assert!(reading
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert!(reading
        .navigation_allowed(Surface::Frame, "https://ok.example/embed")
        .allowed());
    assert!(reading
        .navigation_allowed(Surface::Popup, "https://ok.example/sign-in")
        .allowed());
    let download = reading.navigation_allowed(Surface::Download, "https://ok.example/file.pdf");
    assert!(!download.allowed());
    assert_eq!(download.message(), BLOCKED_DOWNLOAD);
    assert!(!reading
        .navigation_allowed(Surface::Navigate, "https://evil.example/")
        .allowed());

    let mut full = EnforcementGate::open();
    publish(&mut full, &local(1, "full", allow));
    assert!(full
        .navigation_allowed(Surface::Download, "https://ok.example/file.pdf")
        .allowed());
    let foreign = full.navigation_allowed(Surface::Download, "https://evil.example/file.pdf");
    assert!(!foreign.allowed());
    assert_eq!(foreign.message(), BLOCKED_DOWNLOAD);
    assert_eq!(
        full.navigation_allowed(Surface::Popup, "https://evil.example/")
            .message(),
        BLOCKED_WINDOW
    );
}

#[test]
fn spec_benf_004_revisions_and_bad_files() {
    let mut gate = EnforcementGate::open();
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://anywhere.example/")
        .allowed());
    publish(&mut gate, &local(2, "full", r#""ok.example""#));
    assert_eq!(gate.generation(), 1);
    assert_eq!(gate.snapshot().revision().get(), 2);
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert!(!gate
        .navigation_allowed(Surface::Navigate, "https://anywhere.example/")
        .allowed());

    let stale = install_document(&mut gate, &local(2, "full", "\"evil.example\""));
    assert!(matches!(
        stale,
        Err(InstallFault::StaleRevision { recorded: true })
    ));
    let older = install_document(&mut gate, &local(1, "full", "\"evil.example\""));
    assert!(matches!(older, Err(InstallFault::StaleRevision { .. })));
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert!(!gate
        .navigation_allowed(Surface::Navigate, "https://evil.example/")
        .allowed());
    assert_eq!(gate.snapshot().revision().get(), 2);

    let org = document(
        1,
        "read_only",
        r#""org.example""#,
        r#"{"kind":"orgManaged","orgName":"Acme"}"#,
    );
    publish(&mut gate, &org);
    assert!(matches!(
        gate.snapshot().managed_by(),
        ManagedBy::Organization(_)
    ));
    assert_eq!(gate.snapshot().access(), AgentAccessMode::Off);
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://org.example/")
        .allowed());
    assert!(!gate
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert_eq!(gate.generation(), 2);

    let missing = apply_file(
        &mut gate,
        Err(io::Error::new(io::ErrorKind::NotFound, "gone")),
    );
    assert!(missing.is_ok());
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://org.example/")
        .allowed());

    let unreadable = apply_file(&mut gate, Err(io::Error::other("denied")));
    assert!(matches!(
        unreadable,
        Err(InstallFault::Unreadable { recorded: true })
    ));
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://org.example/")
        .allowed());
    assert_eq!(gate.snapshot().revision().get(), 1);

    let mut fresh = EnforcementGate::open();
    let broken = install_document(&mut fresh, "{");
    assert!(matches!(
        broken,
        Err(InstallFault::InvalidDocument { recorded: true })
    ));
    assert!(!fresh
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());
    assert_eq!(
        fresh
            .navigation_allowed(Surface::Navigate, "https://ok.example/")
            .message(),
        BLOCKED_SITE
    );
    let unread = fresh.note_unreadable();
    assert!(matches!(unread, Err(InstallFault::Unreadable { .. })));
    assert!(!fresh.allows(&host("ok.example", 443)));

    let absent = apply_file(
        &mut EnforcementGate::open(),
        Err(io::Error::new(io::ErrorKind::NotFound, "none")),
    );
    assert!(absent.is_ok());
    let mut still_open = EnforcementGate::open();
    apply_file(
        &mut still_open,
        Err(io::Error::new(io::ErrorKind::NotFound, "none")),
    )
    .unwrap();
    assert!(still_open
        .navigation_allowed(Surface::Navigate, "https://ok.example/")
        .allowed());

    publish(
        &mut fresh,
        &local(4, "full", r#""kept.example","not a host""#),
    );
    assert!(fresh
        .navigation_allowed(Surface::Navigate, "https://kept.example/")
        .allowed());
    assert_eq!(
        install_document(&mut fresh, r#"{"browserAccess":"yes"}"#).unwrap_err(),
        InstallFault::InvalidDocument { recorded: true }
    );
    assert!(fresh
        .navigation_allowed(Surface::Navigate, "https://kept.example/")
        .allowed());
}

#[test]
fn spec_benf_005_audit_history() {
    let mut gate = EnforcementGate::with_audit_cap(6);
    publish(&mut gate, &local(5, "full", r#""ok.example""#));
    assert!(gate
        .navigation_allowed(Surface::Navigate, "https://ok.example/a?s3cret-token=1")
        .allowed());
    let denied =
        gate.navigation_allowed(Surface::Download, "https://evil.example/q?s3cret-token=1");
    assert!(!denied.allowed());
    assert!(denied.recorded());
    let first = gate.history().to_vec();
    assert!(first.len() >= 2);
    assert_eq!(gate.history(), first.as_slice());
    let navigate = first
        .iter()
        .find(|record| record.surface() == Surface::Navigate)
        .unwrap();
    assert_eq!(navigate.host(), "ok.example");
    assert_eq!(navigate.port(), 443);
    assert_eq!(navigate.revision(), 5);
    assert!(navigate.allowed());
    assert_eq!(navigate.cause(), Cause::Allowed);
    let download = first
        .iter()
        .find(|record| record.surface() == Surface::Download)
        .unwrap();
    assert_eq!(download.host(), "evil.example");
    assert!(!download.allowed());
    assert_eq!(download.cause(), Cause::Host);
    assert!(!format!("{first:?}").contains("s3cret-token"));

    let stale = install_document(&mut gate, &local(5, "full", "\"evil.example\""));
    assert!(matches!(
        stale,
        Err(InstallFault::StaleRevision { recorded: true })
    ));
    assert!(gate.history().len() > first.len());
    assert_eq!(&gate.history()[..first.len()], first.as_slice());
    assert!(gate.history().iter().any(|record| {
        record.surface() == Surface::Publish && record.cause() == Cause::StaleRevision
    }));

    while gate.history().len() < 6 {
        let _ = gate.navigation_allowed(Surface::Navigate, "https://evil.example/");
    }
    assert_eq!(gate.dropped_records(), 0);
    let kept = gate.history().to_vec();
    let after_cap = gate.navigation_allowed(Surface::Navigate, "https://ok.example/");
    assert!(after_cap.allowed());
    assert!(after_cap.recorded());
    assert_eq!(gate.history().len(), 6);
    assert_eq!(gate.dropped_records(), 1);
    assert_eq!(&gate.history()[..5], &kept[1..]);
    assert_eq!(gate.history().last().unwrap().host(), "ok.example");
    assert!(gate.history().last().unwrap().allowed());

    let drained = gate.drain_history();
    assert_eq!(drained.len(), 6);
    assert!(gate.history().is_empty());

    // Zero audit capacity still fails closed on both installs and navigations.
    let mut zero = EnforcementGate::with_audit_cap(0);
    assert_eq!(
        install_document(&mut zero, &local(1, "full", r#""ok.example""#)),
        Err(InstallFault::AuditFull)
    );
    let closed_gate = EnforcementGate::with_audit_cap(0);
    let mut closed_gate = closed_gate;
    let _ = closed_gate.note_unreadable();
    let denied = closed_gate.navigation_allowed(Surface::Navigate, "https://ok.example/");
    assert!(!denied.allowed());
    assert!(!denied.recorded());
    assert_eq!(denied.message(), BLOCKED_SITE);
}

#[test]
fn spec_benf_008_pieces_a_page_writes_itself() {
    let mut open = EnforcementGate::open();
    let mut listed = EnforcementGate::open();
    publish(&mut listed, &local(1, "full", r#""ok.example""#));
    let mut off = EnforcementGate::open();
    publish(&mut off, &local(1, "off", r#""ok.example""#));
    let mut closed = EnforcementGate::open();
    let _ = closed.note_unreadable();
    for url in [
        "about:blank",
        "about:srcdoc",
        "about:blank#top",
        "blob:https://ok.example/5b1f",
    ] {
        for surface in [Surface::Navigate, Surface::Frame] {
            assert!(open.navigation_allowed(surface, url).allowed(), "{url}");
            assert!(listed.navigation_allowed(surface, url).allowed(), "{url}");
            assert!(!off.navigation_allowed(surface, url).allowed(), "{url}");
            assert!(!closed.navigation_allowed(surface, url).allowed(), "{url}");
        }
        for surface in [Surface::Popup, Surface::Download] {
            assert!(!open.navigation_allowed(surface, url).allowed(), "{url}");
            assert!(!listed.navigation_allowed(surface, url).allowed(), "{url}");
        }
    }
    let other = "blob:https://evil.example/5b1f";
    assert!(open.navigation_allowed(Surface::Frame, other).allowed());
    assert!(!listed.navigation_allowed(Surface::Frame, other).allowed());
    for url in [
        "blob:null/5b1f",
        "blob:file:///etc/passwd",
        "blob:blob:https://ok.example/1",
        "blob:https://user:pw@ok.example/1",
        "about:config",
        "data:text/html,hi",
        "javascript:alert(1)",
        "file:///etc/passwd",
    ] {
        for surface in [Surface::Navigate, Surface::Frame] {
            assert!(!open.navigation_allowed(surface, url).allowed(), "{url}");
            assert!(!listed.navigation_allowed(surface, url).allowed(), "{url}");
        }
    }
}

#[test]
fn spec_benf_006_blocked_copy() {
    let mut gate = EnforcementGate::open();
    publish(&mut gate, &local(1, "full", r#""ok.example""#));
    let site = gate.navigation_allowed(Surface::Navigate, "https://evil.example/a?token=1");
    assert_eq!(site.message(), "This site is blocked.");
    let window = gate.navigation_allowed(Surface::Popup, "https://evil.example/");
    assert_eq!(window.message(), "This window is blocked.");
    let download = gate.navigation_allowed(Surface::Download, "https://evil.example/a.bin");
    assert_eq!(download.message(), "This download is blocked.");
    let page = blocked_document();
    assert!(page.contains("This site is blocked."));
    assert!(!page.contains("token=1"));
    assert!(!page.to_ascii_lowercase().contains("badge"));
    assert!(!page.to_ascii_lowercase().contains("pill"));
    assert!(!page.to_ascii_lowercase().contains("chip"));
    let exact = blocked_page_url();
    assert!(gate.navigation_allowed(Surface::Navigate, exact).allowed());
    assert!(!gate
        .navigation_allowed(Surface::Navigate, "data:text/html,not-the-blocked-page")
        .allowed());
    assert!(!gate.navigation_allowed(Surface::Download, exact).allowed());
    assert!(!exact.contains("token"));
}

#[test]
fn spec_benf_004_absent_browser_access_is_full() {
    let mut gate = EnforcementGate::open();
    publish(
        &mut gate,
        r#"{"agentAccess":"on","allowlist":["ok.example"],"revision":1,"source":{"kind":"local"}}"#,
    );
    assert_eq!(gate.snapshot().access(), AgentAccessMode::On);
    assert!(gate
        .navigation_allowed(Surface::Download, "https://ok.example/a")
        .allowed());
}
