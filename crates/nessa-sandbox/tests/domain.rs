use nessa_deployment_core::{DeploymentId, StoreIncarnation};
use nessa_sandbox::{
    egress::DEFAULT_HOSTS, Generation, HostName, InstanceKey, InstanceNonce, RunId, SandboxId,
    SandboxIdError,
};

const CONVERSATION: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

#[test]
fn a_sandbox_is_named_by_its_conversation() {
    let sandbox = SandboxId::for_conversation(CONVERSATION).unwrap();
    assert_eq!(sandbox.as_str(), format!("sbx-{CONVERSATION}"));
    assert_eq!(sandbox.as_str().len(), SandboxId::MAX_BYTES);
    assert_eq!(sandbox.conversation(), CONVERSATION);
    assert_eq!(SandboxId::parse(sandbox.as_str()), Ok(sandbox));
    for refused in [
        "",
        "0B7C2F4E-1A2B-4C3D-8E9F-A0B1C2D3E4F5",
        "0b7c2f4e1a2b4c3d8e9fa0b1c2d3e4f5",
        "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f",
        "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4fg",
        "../../etc/passwd-aaaa-aaaa-aaaaaaaaaaaa",
    ] {
        assert_eq!(
            SandboxId::for_conversation(refused),
            Err(SandboxIdError::NotAConversation),
            "{refused}"
        );
    }
    assert_eq!(
        SandboxId::parse(CONVERSATION),
        Err(SandboxIdError::NotASandbox)
    );
}

#[test]
fn a_generation_counts_from_one_and_keeps_the_key_within_a_label() {
    assert_eq!(Generation::FIRST.get(), 1);
    assert_eq!(Generation::new(0), Err(SandboxIdError::GenerationZero));
    assert_eq!(Generation::FIRST.next().unwrap().get(), 2);
    let last = Generation::new(Generation::MAX).unwrap();
    assert_eq!(last.next(), Err(SandboxIdError::GenerationExhausted));
    let key = InstanceKey {
        sandbox: SandboxId::for_conversation(CONVERSATION).unwrap(),
        store: StoreIncarnation::from_bytes([0x5a; 16]),
        generation: last,
    };
    assert_eq!(key.name().len(), InstanceKey::MAX_NAME_BYTES);
}

#[test]
fn an_instance_key_names_its_store_incarnation_and_generation() {
    let store = StoreIncarnation::parse("5a5a5a5a-0000-4000-8000-000000000000").unwrap();
    let key = InstanceKey {
        sandbox: SandboxId::for_conversation(CONVERSATION).unwrap(),
        store,
        generation: Generation::new(7).unwrap(),
    };
    assert_eq!(key.name(), format!("sbx-{CONVERSATION}-5a5a5a5a-g7"));
    let deployment = DeploymentId::new("acme").unwrap();
    assert_eq!(
        key.workload_name(&deployment),
        format!("sbx-{CONVERSATION}-5a5a5a5a-g7.sandboxes.acme.nessa.internal")
    );
    assert_ne!(
        key.workload_name(&deployment),
        deployment.replica_name(),
        "a sandbox is never named as a replica"
    );
    let next = key.next_generation().unwrap();
    assert_eq!(next.name(), format!("sbx-{CONVERSATION}-5a5a5a5a-g8"));
    let restored = InstanceKey {
        store: StoreIncarnation::from_bytes([0x17; 16]),
        ..key.clone()
    };
    assert_ne!(
        restored.name(),
        key.name(),
        "a restore renews the incarnation, so no key repeats"
    );
}

#[test]
fn a_nonce_and_a_run_read_back_as_written() {
    let nonce = InstanceNonce([0xa5; 16]);
    assert_eq!(nonce.to_string(), "a5".repeat(16));
    assert_eq!(InstanceNonce::parse(&nonce.to_string()), Ok(nonce));
    assert_eq!(InstanceNonce::parse("a5"), Err(SandboxIdError::NotANonce));
    assert_eq!(
        InstanceNonce::parse(&"A5".repeat(16)),
        Err(SandboxIdError::NotANonce)
    );
    assert_eq!(RunId::new(CONVERSATION).unwrap().as_str(), CONVERSATION);
    assert_eq!(RunId::new("run-1"), Err(SandboxIdError::NotARun));
}

#[test]
fn the_default_egress_hosts_are_registries_over_https() {
    assert!(!DEFAULT_HOSTS.is_empty());
    for host in DEFAULT_HOSTS {
        assert_eq!(host.port, 443);
        HostName::new(host.host).unwrap();
    }
    let mut names: Vec<&str> = DEFAULT_HOSTS.iter().map(|host| host.host).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), DEFAULT_HOSTS.len());
    assert_eq!(
        HostName::new("*.npmjs.org").unwrap().as_str(),
        "*.npmjs.org"
    );
    for refused in [
        "",
        "Example.com",
        "a..b",
        "-a.com",
        "a.*.com",
        &"a".repeat(254),
    ] {
        assert_eq!(
            HostName::new(refused),
            Err(SandboxIdError::NotAHost),
            "{refused}"
        );
    }
}

#[test]
fn host_names_require_canonical_dns_or_ipv4_without_ports_ipv6_trailing_dots_or_broad_wildcards() {
    for accepted in ["localhost", "api.github.com", "*.npmjs.org", "127.0.0.1"] {
        assert_eq!(
            HostName::new(accepted).unwrap().as_str(),
            accepted,
            "{accepted}"
        );
    }
    for refused in [
        "*.com",
        "*.local",
        "api.github.com:443",
        "*.npmjs.org:443",
        "127.0.0.1:443",
        "::1",
        "[::1]",
        "::ffff:127.0.0.1",
        "api.github.com.",
        "localhost.",
        "*.npmjs.org.",
    ] {
        assert_eq!(
            HostName::new(refused),
            Err(SandboxIdError::NotAHost),
            "{refused}"
        );
    }
}

#[test]
fn hex_is_parsed_only_from_lowercase_ascii_digits_of_the_exact_length() {
    let digest = "ab".repeat(32);
    assert_eq!(
        nessa_sandbox::domain::parse_hex::<32>(&digest),
        Some([0xab; 32])
    );
    let multibyte = format!("€{}", "a".repeat(61));
    assert_eq!(multibyte.len(), 64);
    assert_eq!(nessa_sandbox::domain::parse_hex::<32>(&multibyte), None);
    assert_eq!(
        nessa_sandbox::domain::parse_hex::<32>(&"AB".repeat(32)),
        None
    );
    assert_eq!(
        nessa_sandbox::domain::parse_hex::<32>(&"ab".repeat(31)),
        None
    );
    assert_eq!(
        nessa_sandbox::domain::parse_hex::<32>(&"zz".repeat(32)),
        None
    );
}
