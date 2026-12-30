use nessa_host_pattern::HostPattern;
use nessa_protocol::sandbox_runner::EgressPolicy;

pub fn host_matches(pattern: &str, host: &str) -> bool {
    let Ok(parsed) = HostPattern::parse(pattern) else {
        return false;
    };
    parsed.port().is_none() && parsed.matches(host, 1)
}

pub fn allows(policy: &EgressPolicy, host: &str, port: u16) -> bool {
    if port == 0 {
        return false;
    }
    policy
        .hosts
        .iter()
        .any(|allowed| allowed.port == port && host_matches(&allowed.host, host))
}

#[cfg(test)]
mod tests {
    use nessa_protocol::sandbox_runner::EgressHost;

    use super::*;

    #[test]
    fn exact_dns_and_case_folding() {
        assert!(host_matches("registry.npmjs.org", "registry.npmjs.org"));
        assert!(host_matches("Registry.NPMJS.org", "REGISTRY.npmjs.ORG."));
        assert!(host_matches("example.com.", "example.com"));
        assert!(!host_matches("example.com", "sub.example.com"));
        assert!(!host_matches("example.com", "evilexample.com"));
    }

    #[test]
    fn wildcard_dns_matching() {
        assert!(host_matches("*.github.com", "api.github.com"));
        assert!(host_matches("*.github.com", "a.b.github.com"));
        assert!(host_matches("*.GitHub.COM", "API.GITHUB.COM."));
        assert!(!host_matches("*.github.com", "github.com"));
        assert!(!host_matches("*.github.com", "evilgithub.com"));
        assert!(!host_matches("*.github.com", "api.github.com.evil"));
    }

    #[test]
    fn ip_address_canonicalization() {
        assert!(host_matches("10.99.0.1", "10.99.0.1"));
        assert!(host_matches("10.99.0.1", "::ffff:10.99.0.1"));
        assert!(host_matches("2001:db8::1", "2001:db8:0:0:0:0:0:1"));
        assert!(host_matches("[::1]", "::1"));
        assert!(!host_matches("10.99.0.1", "10.99.0.2"));
    }

    #[test]
    fn rejects_broad_and_malformed_patterns_fail_closed() {
        for bad_pattern in [
            "",
            "*",
            "*.",
            "*.com",
            "*.example",
            "*.*.example.com",
            "a.*.example.com",
            "*.10.99.0.1",
            "example.com:443",
            "[::1]:443",
            "https://example.com",
            "user@example.com",
            "example.com/path",
            "example.com..",
            "-bad.example.com",
            "bad-.example.com",
            "a..example.com",
            "exam ple.com",
        ] {
            assert!(
                !host_matches(bad_pattern, "api.example.com"),
                "pattern {bad_pattern:?} must not match"
            );
            assert!(
                !host_matches(bad_pattern, bad_pattern),
                "pattern {bad_pattern:?} must not self-match"
            );
        }
    }

    #[test]
    fn rejects_malformed_candidate_hosts_fail_closed() {
        for bad_host in [
            "",
            "example.com..",
            "api.example.com...",
            "-bad.example.com",
            "bad-.example.com",
            "bad_label.example.com",
            "https://api.example.com",
            "user@api.example.com",
            "api.example.com:443",
            "api.example.com/path",
        ] {
            assert!(
                !host_matches("*.example.com", bad_host),
                "host {bad_host:?} must not match wildcard"
            );
            assert!(
                !host_matches("example.com", bad_host),
                "host {bad_host:?} must not match exact"
            );
        }
    }

    #[test]
    fn allows_checks_port_and_fails_closed_on_zero_port() {
        let policy = EgressPolicy {
            revision: 1,
            hosts: vec![
                EgressHost {
                    host: "*.com".to_owned(),
                    port: 443,
                },
                EgressHost {
                    host: "example.com".to_owned(),
                    port: 0,
                },
                EgressHost {
                    host: "*.github.com".to_owned(),
                    port: 443,
                },
            ],
            git_hosts: Vec::new(),
        };
        assert!(allows(&policy, "api.github.com", 443));
        assert!(!allows(&policy, "api.github.com", 80));
        assert!(!allows(&policy, "evil.com", 443));
        assert!(!allows(&policy, "example.com", 0));
    }
}
