use nessa_host_pattern::{
    EndpointHost, HostPattern, HostShape, PatternError, PatternSet, WildcardScope, MAX_PATTERNS,
};

fn oracle(pattern: &HostPattern, host: &EndpointHost, port: u16) -> bool {
    if port == 0 || pattern.port().is_some_and(|required| required != port) {
        return false;
    }
    match pattern.shape() {
        HostShape::ExactDns(name) => host.dns() == Some(name),
        HostShape::ExactIp(addr) => host.ip() == Some(addr),
        HostShape::WildcardDns(suffix) => host.dns().is_some_and(|name| {
            let name_labels: Vec<&str> = name.split('.').collect();
            let suffix_labels: Vec<&str> = suffix.split('.').collect();
            name_labels.len() > suffix_labels.len()
                && name_labels[name_labels.len() - suffix_labels.len()..] == suffix_labels[..]
        }),
    }
}

#[test]
fn prop_hostpat_001_finite_match() {
    let patterns = [
        "a.corp.example",
        "*.corp.example",
        "*.corp.example:443",
        "a.corp.example:443",
        "192.0.2.1",
        "192.0.2.1:80",
        "[2001:db8::1]",
        "[2001:db8::1]:443",
        "localhost",
        "localhost:1",
    ];
    let hosts = [
        "a.corp.example",
        "evilcorp.example",
        "corp.example",
        "a.b.corp.example",
        "A.CORP.EXAMPLE.",
        "192.0.2.1",
        "::ffff:192.0.2.1",
        "2001:db8::1",
        "[2001:db8::1]",
        "2001:db8:0:0:0:0:0:1",
        "localhost",
        "LOCALHOST.",
        "not a host",
        "https://a.corp.example",
        "",
        "a.corp.example:443",
    ];
    let ports = [0u16, 1, 80, 443, 65535];
    for text in patterns {
        let pattern = HostPattern::parse(text).unwrap();
        assert_eq!(
            HostPattern::parse(&pattern.to_string()).unwrap(),
            pattern,
            "{text}"
        );
        for host in hosts {
            for port in ports {
                let expected = EndpointHost::parse(host)
                    .ok()
                    .is_some_and(|parsed| oracle(&pattern, &parsed, port));
                assert_eq!(
                    pattern.matches(host, port),
                    expected,
                    "{text} against {host}:{port}"
                );
            }
        }
    }

    let unicode = HostPattern::parse("Bücher.example").unwrap();
    let folded = HostPattern::parse("bücher.example").unwrap();
    assert_eq!(unicode, folded);
    assert!(unicode.to_string().starts_with("xn--"));
    assert_eq!(HostPattern::parse(&unicode.to_string()).unwrap(), unicode);
    let wild = HostPattern::parse("*.Bücher.example").unwrap();
    assert!(wild.matches("a.bücher.example", 443));
    assert!(wild.matches(&format!("a.{}", unicode), 443));
    assert!(!wild.matches("bücher.example", 443));
    assert!(!wild.matches("evilbücher.example", 443));
    assert!(wild.matches("evil.bücher.example", 9));

    let mapped = HostPattern::parse("192.0.2.1").unwrap();
    assert_eq!(HostPattern::parse("::ffff:192.0.2.1").unwrap(), mapped);
    assert_eq!(HostPattern::parse("[::ffff:192.0.2.1]").unwrap(), mapped);
    assert!(mapped.matches("::ffff:192.0.2.1", 9));
    assert!(mapped.matches("[::ffff:192.0.2.1]", 9));

    let v6 = HostPattern::parse("[2001:db8::1]:443").unwrap();
    assert_eq!(v6.to_string(), "[2001:db8::1]:443");
    assert!(v6.matches("2001:db8:0:0:0:0:0:1", 443));
    assert!(!v6.matches("2001:db8::1", 80));
    assert_eq!(
        HostPattern::parse("2001:db8::1").unwrap().to_string(),
        "2001:db8::1"
    );
}

#[test]
fn spec_hostpat_002_credentials() {
    for text in [
        "user:password@corp.example",
        "user@corp.example",
        "user:password@corp.example:443",
        "user:password@[::1]:443",
    ] {
        assert!(
            HostPattern::parse(text).is_err(),
            "{text} parsed {}",
            HostPattern::parse(text).unwrap()
        );
    }
}

#[test]
fn spec_hostpat_002_scheme_and_path() {
    for text in [
        "https://corp.example",
        "http://corp.example/path",
        "http://corp.example:443",
        "corp.example/path",
        "corp.example?x=1",
        "corp.example#frag",
        "//corp.example",
        "corp.example:443/path",
        "http://user:password@corp.example/path",
    ] {
        assert!(HostPattern::parse(text).is_err(), "{text}");
    }
}

#[test]
fn spec_hostpat_002_broad_wildcard() {
    assert_eq!(HostPattern::parse("*"), Err(PatternError::TooBroad));
    assert_eq!(HostPattern::parse("*."), Err(PatternError::TooBroad));
    assert_eq!(HostPattern::parse("*.com"), Err(PatternError::TooBroad));
    assert_eq!(HostPattern::parse("*.example"), Err(PatternError::TooBroad));
    assert_eq!(
        HostPattern::parse_with("*", WildcardScope::Broad),
        Err(PatternError::TooBroad)
    );
    assert!(HostPattern::parse_with("*.com", WildcardScope::Broad).is_ok());
    let broad = HostPattern::parse_with("*.com", WildcardScope::Broad).unwrap();
    assert!(broad.is_single_label_wildcard());
    assert!(broad.matches("a.com", 1));
    assert!(broad.matches("a.b.com", 1));
    assert!(!broad.matches("com", 1));
    assert!(!broad.matches("acom", 1));
    assert!(!broad.matches("evilcom", 1));
    assert!(!broad.matches("192.0.2.1", 1));
    assert!(HostPattern::parse("*.corp.example").is_ok());
    assert!(!HostPattern::parse("*.corp.example")
        .unwrap()
        .is_single_label_wildcard());
    for text in ["*.*.example", "a.*.example", "*example.com", "*.", " "] {
        assert!(
            HostPattern::parse_with(text, WildcardScope::Broad).is_err(),
            "{text}"
        );
    }
}

#[test]
fn spec_hostpat_002_address_boundary() {
    let pattern = HostPattern::parse("*.corp.example").unwrap();
    assert!(pattern.matches("a.corp.example", 443));
    assert!(pattern.matches("a.b.corp.example", 443));
    assert!(pattern.matches("A.CORP.EXAMPLE.", 443));
    assert!(!pattern.matches("evilcorp.example", 443));
    assert!(!pattern.matches("corp.example", 443));
    assert!(!pattern.matches("notcorp.example", 443));
    assert!(!pattern.matches("a.corp.example.com", 443));
    assert!(!pattern.matches("192.0.2.1", 443));
    assert!(!pattern.matches("corp.example.evil", 443));

    for text in [
        "",
        ".",
        "..",
        "a..b",
        ".example",
        "example..",
        "example...",
        "-a.example",
        "a-.example",
        "exam ple.com",
        "ex\nample.com",
        "127.0.0.01",
        "*.1.2.3.4",
        "*.[::1]",
        "a.7",
        "7",
        &"a".repeat(64),
    ] {
        assert!(HostPattern::parse(text).is_err(), "{text}");
    }
    assert!(HostPattern::parse("192.0.2.1.").is_ok());
    assert_eq!(
        HostPattern::parse("192.0.2.1.").unwrap(),
        HostPattern::parse("192.0.2.1").unwrap()
    );
    assert!(HostPattern::parse("7.a").is_ok());
    assert!(HostPattern::parse("localhost").is_ok());
    assert_eq!(
        HostPattern::parse("EXAMPLE.COM.").unwrap(),
        HostPattern::parse("example.com").unwrap()
    );
}

#[test]
fn spec_hostpat_002_port() {
    let any = HostPattern::parse("corp.example").unwrap();
    let web = HostPattern::parse("corp.example:443").unwrap();
    assert!(any.matches("corp.example", 80));
    assert!(any.matches("corp.example", 443));
    assert!(any.matches("corp.example", 65535));
    assert!(!any.matches("corp.example", 0));
    assert!(web.matches("corp.example", 443));
    assert!(!web.matches("corp.example", 80));
    assert!(web.covers(&HostPattern::parse("corp.example:443").unwrap()));
    assert!(any.covers(&web));
    assert!(!web.covers(&any));
    assert_eq!(web.to_string(), "corp.example:443");

    let v6 = HostPattern::parse("[::1]:443").unwrap();
    assert!(v6.matches("::1", 443));
    assert!(v6.matches("[::1]", 443));
    assert!(!v6.matches("::1", 80));
    assert_eq!(v6.to_string(), "[::1]:443");

    for text in [
        "corp.example:0",
        "corp.example:0443",
        "corp.example:65536",
        "corp.example:",
        ":443",
        "[::1]:0",
        "[::1]:0443",
        "[::1]:",
        "corp.example:443:80",
    ] {
        assert!(HostPattern::parse(text).is_err(), "{text}");
    }
}

#[test]
fn prop_hostpat_003_finite_shrink() {
    let texts = [
        "a.corp.example",
        "b.corp.example",
        "*.corp.example",
        "*.corp.example:443",
        "a.corp.example:443",
        "192.0.2.1",
        "192.0.2.1:443",
        "localhost",
    ];
    let patterns: Vec<HostPattern> = texts
        .into_iter()
        .map(|text| HostPattern::parse(text).unwrap())
        .collect();
    assert!(patterns.iter().all(|pattern| pattern.covers(pattern)));
    let sets: Vec<PatternSet> = (0..1u32 << patterns.len())
        .map(|mask| {
            PatternSet::new(
                patterns
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| mask & (1 << index) != 0)
                    .map(|(_, pattern)| pattern.clone()),
            )
            .unwrap()
        })
        .collect();
    for previous in &sets {
        assert!(!previous.is_shrink_of(previous));
        for next in &sets {
            assert_eq!(
                next.is_growth_of(previous),
                previous.is_shrink_of(next),
                "growth is shrink with the sets swapped"
            );
            let lost = lost_host(previous, next);
            assert_eq!(
                next.is_shrink_of(previous),
                lost.is_some(),
                "shrink {previous:?} -> {next:?} witness {lost:?}"
            );
            if let Some((host, port)) = &lost {
                assert!(previous.matches(host, *port));
                assert!(!next.matches(host, *port));
            }
        }
    }

    let one = HostPattern::parse("a.example").unwrap();
    assert!(PatternSet::new((0..MAX_PATTERNS).map(|_| one.clone())).is_ok());
    assert!(PatternSet::new((0..=MAX_PATTERNS).map(|_| one.clone())).is_err());
    let folded = HostPattern::parse("A.example.").unwrap();
    assert_eq!(PatternSet::new([one.clone(), folded]).unwrap().len(), 1);
}

fn lost_host(previous: &PatternSet, next: &PatternSet) -> Option<(String, u16)> {
    for pattern in previous.iter() {
        for (host, port) in candidates(pattern) {
            if previous.matches(&host, port) && !next.matches(&host, port) {
                return Some((host, port));
            }
        }
    }
    None
}

fn candidates(pattern: &HostPattern) -> Vec<(String, u16)> {
    let hosts = match pattern.shape() {
        HostShape::ExactDns(name) => vec![name.to_owned()],
        HostShape::ExactIp(addr) => vec![addr.to_string()],
        HostShape::WildcardDns(suffix) => {
            vec![format!("zz.{suffix}"), format!("a.b.{suffix}")]
        }
    };
    let ports = match pattern.port() {
        Some(port) => vec![port],
        None => vec![1, 80, 443, 65535],
    };
    hosts
        .into_iter()
        .flat_map(|host| ports.iter().copied().map(move |port| (host.clone(), port)))
        .collect()
}
