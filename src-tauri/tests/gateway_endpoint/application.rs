use super::*;
use nessa_gateway_endpoint::{
    application::{unanswered, EndpointDiscovery},
    domain::{EndpointIdentity, GatewayEndpoint},
};
use std::{io, sync::Arc};

struct Fixed(Result<Option<GatewayEndpoint>, io::Error>);

impl EndpointDiscovery for Fixed {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>> {
        match &self.0 {
            Ok(value) => Ok(value.clone()),
            Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
        }
    }
}

fn endpoint() -> GatewayEndpoint {
    GatewayEndpoint::new(
        "ws://127.0.0.1:9137".into(),
        EndpointIdentity::new("5485b918-1eeb-4a4a-ad1d-9fdc70dfa231".into(), 4711).unwrap(),
    )
    .unwrap()
}

#[test]
fn stage_and_requested_credential_destination_must_match_the_verified_endpoint() {
    let access = GatewayEndpointAccess::new("prod".into(), Arc::new(Fixed(Ok(Some(endpoint())))));
    assert_eq!(
        access.resolve("prod").unwrap(),
        Some("ws://127.0.0.1:9137".into())
    );
    assert!(access.resolve("dev").is_err());
    assert!(access
        .permits_credential_for("prod", "ws://127.0.0.1:9137")
        .is_ok());
    assert!(access
        .permits_credential_for("prod", "ws://127.0.0.1:7420")
        .is_err());
}

#[test]
fn malformed_or_mismatched_publication_failure_is_not_absence() {
    let access = GatewayEndpointAccess::new(
        "prod".into(),
        Arc::new(Fixed(Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "identity mismatch",
        )))),
    );
    assert!(access.resolve("prod").is_err());
    assert!(access
        .permits_credential_for("prod", "ws://127.0.0.1:7420")
        .is_err());
}

struct Unanswering;

impl EndpointDiscovery for Unanswering {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>> {
        Err(unanswered(io::ErrorKind::ConnectionRefused.into()))
    }
}

#[test]
fn spec_gwstart_006_a_gateway_that_does_not_answer_is_not_a_bad_record() {
    let gone = GatewayEndpointAccess::new("prod".into(), Arc::new(Unanswering));
    assert!(matches!(
        gone.resolve("prod"),
        Err(EndpointError::Unanswered(_))
    ));
    assert!(matches!(
        gone.permits_credential_for("prod", "ws://127.0.0.1:7420"),
        Err(EndpointError::Unanswered(_))
    ));
    let malformed = GatewayEndpointAccess::new(
        "prod".into(),
        Arc::new(Fixed(Err(io::ErrorKind::ConnectionRefused.into()))),
    );
    assert!(matches!(
        malformed.resolve("prod"),
        Err(EndpointError::Unavailable(_))
    ));
}
