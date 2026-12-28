use nessa_auth_pairing::domain::pairing::{peer_principal, ConsentClass, DeviceKey};
use nessa_auth_ports::domain::PrincipalId;

#[test]
fn the_class_decides_which_principal_a_credential_names() {
    let owner = PrincipalId::new("owner").unwrap();
    let key = DeviceKey::new([0xab; DeviceKey::LENGTH]);
    let other = DeviceKey::new([0x01; DeviceKey::LENGTH]);
    assert_eq!(
        ConsentClass::DeviceRead
            .credential_principal(&owner, &key)
            .unwrap(),
        owner
    );
    let peer = ConsentClass::PeerRead
        .credential_principal(&owner, &key)
        .unwrap();
    assert_eq!(peer, peer_principal(&key).unwrap());
    assert_eq!(peer.as_str(), format!("gateway:{}", "ab".repeat(32)));
    assert_ne!(peer, owner);
    assert_ne!(peer, peer_principal(&other).unwrap());
    assert_eq!(
        ConsentClass::parse("gateway-conversation-read"),
        Some(ConsentClass::DeviceRead)
    );
    assert_eq!(
        ConsentClass::parse("peer-gateway-conversation-read"),
        Some(ConsentClass::PeerRead)
    );
    assert_eq!(
        ConsentClass::parse("peer-gateway-environment-serve"),
        Some(ConsentClass::PeerEnvironment)
    );
    assert_eq!(ConsentClass::parse("gateway"), None);
    assert_eq!(
        ConsentClass::PeerEnvironment
            .credential_principal(&owner, &key)
            .unwrap(),
        peer
    );
    assert!(ConsentClass::PeerEnvironment.is_peer());
    assert!(ConsentClass::PeerRead.is_peer());
    assert!(!ConsentClass::DeviceRead.is_peer());
}
