use nessa_protocol::sandbox_runner::EgressPolicy;

pub fn host_matches(pattern: &str, host: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match pattern.strip_prefix("*.") {
        Some(suffix) => host
            .strip_suffix(suffix)
            .and_then(|head| head.strip_suffix('.'))
            .is_some_and(|head| !head.is_empty()),
        None => pattern == host,
    }
}

pub fn allows(policy: &EgressPolicy, host: &str, port: u16) -> bool {
    policy
        .hosts
        .iter()
        .any(|allowed| allowed.port == port && host_matches(&allowed.host, host))
}
