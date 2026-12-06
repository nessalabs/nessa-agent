use nessa_deployment::{
    CellId, DeploymentId, EgressEndpoint, Epoch, IdentityError, Incarnation, ReplicaId, SlotId,
    MAX_LABEL_BYTES,
};

#[test]
fn a_label_is_kept_exactly() {
    assert_eq!(CellId::new("eu-1").unwrap().as_str(), "eu-1");
    assert_eq!(DeploymentId::new("acme").unwrap().as_str(), "acme");
    assert_eq!(SlotId::new("a0").unwrap().as_str(), "a0");
}

#[test]
fn a_label_is_one_lowercase_dns_label() {
    assert_eq!(
        CellId::new(""),
        Err(IdentityError::Empty { field: "cell id" })
    );
    assert_eq!(
        DeploymentId::new("a".repeat(MAX_LABEL_BYTES + 1)),
        Err(IdentityError::TooLong {
            field: "deployment id"
        })
    );
    assert!(DeploymentId::new("a".repeat(MAX_LABEL_BYTES)).is_ok());
    for refused in [
        "Acme",
        "acme corp",
        "-acme",
        "acme-",
        "acme.io",
        "ácme",
        "acme\n",
    ] {
        assert_eq!(
            SlotId::new(refused),
            Err(IdentityError::NotALabel { field: "slot id" }),
            "{refused:?}"
        );
    }
}

#[test]
fn an_epoch_starts_at_one_and_only_goes_up() {
    assert_eq!(Epoch::new(0), Err(IdentityError::Zero { field: "epoch" }));
    assert_eq!(Epoch::new(1), Ok(Epoch::FIRST));
    let second = Epoch::FIRST.next().unwrap();
    assert_eq!(second.get(), 2);
    assert!(second > Epoch::FIRST);
    assert_eq!(
        Epoch::new(u64::MAX).unwrap().next(),
        Err(IdentityError::Exhausted { field: "epoch" })
    );
}

#[test]
fn a_restart_is_the_same_slot_at_the_next_incarnation() {
    let slot = SlotId::new("a").unwrap();
    let first = ReplicaId::new(slot.clone(), Incarnation::FIRST);
    let restarted = first.restarted().unwrap();
    assert_eq!(restarted.slot(), &slot);
    assert_eq!(restarted.incarnation().get(), 2);
    assert_ne!(restarted, first);
    assert_eq!(
        Incarnation::new(0),
        Err(IdentityError::Zero {
            field: "incarnation"
        })
    );
    assert_eq!(
        ReplicaId::new(slot, Incarnation::new(u64::MAX).unwrap()).restarted(),
        Err(IdentityError::Exhausted {
            field: "incarnation"
        })
    );
}

#[test]
fn every_refusal_says_what_was_wrong() {
    let messages = [
        IdentityError::Empty { field: "cell id" }.to_string(),
        IdentityError::TooLong { field: "cell id" }.to_string(),
        IdentityError::NotALabel { field: "cell id" }.to_string(),
        IdentityError::Exhausted { field: "epoch" }.to_string(),
        IdentityError::Zero { field: "epoch" }.to_string(),
    ];
    assert_eq!(
        messages,
        [
            "cell id must not be empty",
            "cell id must be at most 63 bytes",
            "cell id must be lowercase letters, digits and inner hyphens",
            "epoch cannot go higher",
            "epoch starts at 1",
        ]
    );
}

#[test]
fn a_sandbox_names_its_own_deployments_egress() {
    let deployment = DeploymentId::new("acme").unwrap();
    let sandbox = deployment.sandbox_name("s1-0a1b2c3d-g1");
    assert_eq!(sandbox, "s1-0a1b2c3d-g1.sandboxes.acme.nessa.internal");
    assert_eq!(
        DeploymentId::of_sandbox_name(&sandbox),
        Some(deployment.clone())
    );
    assert_eq!(deployment.egress_name(), "egress.acme.nessa.internal");
    for other in [
        "acme.replicas.nessa.internal",
        ".sandboxes.acme.nessa.internal",
        "a.b.sandboxes.acme.nessa.internal",
        "s1.sandboxes.a.b.nessa.internal",
        "s1.sandboxes.ACME.nessa.internal",
        "s1.sandboxes.acme.nessa.internal.evil",
    ] {
        assert_eq!(DeploymentId::of_sandbox_name(other), None, "{other}");
    }
}

#[test]
fn an_egress_endpoint_is_an_https_host_and_port() {
    for (url, shown) in [
        ("https://egress.example", "https://egress.example:443"),
        ("https://127.0.0.1:7443", "https://127.0.0.1:7443"),
        (
            "https://Egress.Example:8443/",
            "https://egress.example:8443",
        ),
    ] {
        let endpoint = EgressEndpoint::parse(url).unwrap_or_else(|| panic!("{url}"));
        assert_eq!(endpoint.to_string(), shown);
        assert_eq!(EgressEndpoint::parse(shown), Some(endpoint));
    }
    for bad in [
        "http://egress.example:443",
        "https://",
        "https://:443",
        "https://egress.example:0",
        "https://egress.example:0443",
        "https://egress.example:70000",
        "https://egress.example/v1",
        "https://user@egress.example",
        "https://egress.example:443/v1",
        "https://-egress.example",
        "https://egress_example",
    ] {
        assert_eq!(EgressEndpoint::parse(bad), None, "{bad}");
    }
}
