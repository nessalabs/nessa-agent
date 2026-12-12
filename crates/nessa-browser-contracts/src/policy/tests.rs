use super::{
    AgentAccessMode, BrowserPolicyProvider, FakePolicyProvider, ManagedBy, OrgLabel, PolicySnapshot,
};
use crate::identity::PolicyRevision;
use crate::page::ConcreteHost;

#[test]
fn spec_bcon_007_publish_bumps_generation() {
    assert_eq!(AgentAccessMode::Off.as_str(), "off");
    assert_eq!(
        AgentAccessMode::LocalGatewayOnly.as_str(),
        "local_gateway_only"
    );
    assert_eq!(AgentAccessMode::On.as_str(), "on");

    let mut provider = FakePolicyProvider::new();
    assert_eq!(provider.generation(), 0);
    assert_eq!(provider.snapshot().access(), AgentAccessMode::Off);
    let label = OrgLabel::parse("Acme").expect("label");
    assert!(OrgLabel::parse("").is_err());
    assert!(OrgLabel::parse(&"a".repeat(201)).is_err());
    assert!(OrgLabel::parse(" Acme").is_err());
    let snapshot = PolicySnapshot::new(
        PolicyRevision::new(3),
        AgentAccessMode::LocalGatewayOnly,
        true,
        true,
        ManagedBy::Organization(label.clone()),
    );
    provider.publish(snapshot.clone(), []);
    assert_eq!(provider.generation(), 1);
    assert_eq!(provider.snapshot(), snapshot);
    assert!(provider.snapshot().proxy_configured());
    assert!(provider.snapshot().extra_ca_configured());
    assert_eq!(
        provider.snapshot().managed_by(),
        &ManagedBy::Organization(label)
    );
    provider.publish(snapshot, []);
    assert_eq!(provider.generation(), 2);
}

#[test]
fn spec_bcon_007_allows_is_the_hook() {
    let mut provider = FakePolicyProvider::new();
    let allowed = ConcreteHost::new("example.com", 443).expect("host");
    provider.publish(provider.snapshot(), [allowed.clone()]);
    assert!(provider.allows(&allowed));
    assert!(!provider.allows(&ConcreteHost::new("example.com", 80).expect("port")));
    assert!(!provider.allows(&ConcreteHost::new("evil.example.com", 443).expect("other")));
    assert!(ConcreteHost::new("*.example.com", 443).is_err());
    assert!(ConcreteHost::new("example.com", 0).is_err());
}
