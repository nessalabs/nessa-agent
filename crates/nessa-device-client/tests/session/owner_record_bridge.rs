use super::*;

#[test]
fn a_selected_route_cannot_turn_a_bad_relay_into_direct() {
    for address in [
        "relay.example:47651",
        "127.0.0.1:0",
        "0.0.0.0:47651",
        "[::]:47651",
    ] {
        assert!(matches!(
            NativeOwnerRecordRoute::Relay {
                address: address.into()
            }
            .relay(),
            Err(NativeCallError::InvalidArgument),
        ));
    }
    assert_eq!(NativeOwnerRecordRoute::Direct.relay().unwrap(), None);
    assert_eq!(
        NativeOwnerRecordRoute::Relay {
            address: "[::1]:47651".into()
        }
        .relay()
        .unwrap(),
        Some("[::1]:47651".parse().unwrap()),
    );
}
