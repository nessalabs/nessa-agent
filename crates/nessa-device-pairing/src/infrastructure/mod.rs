mod announcer;
#[cfg(target_os = "macos")]
mod announcer_macos;
mod connection;
mod identity;
#[cfg(unix)]
mod linking_audit;
mod listener;
mod machine_name;
mod owner_admission;
mod owner_commands;
mod protected;
mod registration;
mod runtime;
mod tls_stream;
pub use announcer::{MulticastAnnouncer, GATEWAY_KEY, LINKING_SERVICE};
#[cfg(target_os = "macos")]
pub use announcer_macos::SystemAnnouncer;

/// This platform's announcer. On macOS the system responder sends the
/// announcement, since Local Network privacy drops a background gateway's
/// own multicast; elsewhere the gateway answers itself.
pub fn platform_announcer() -> std::sync::Arc<dyn crate::application::LinkingAnnouncer> {
    #[cfg(target_os = "macos")]
    {
        std::sync::Arc::new(SystemAnnouncer)
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::sync::Arc::new(MulticastAnnouncer)
    }
}
pub use connection::{
    NativeConnectionError, NativeConnectionFailure, NativeEnrollmentConnections,
    PendingRecordCarrier, RecordCarrier, RelayPermit, SelectedRecordCarrier, TunnelPermit,
};
pub use connection::{RELAY_CAPACITY, TUNNEL_CAPACITY};
pub use identity::{restore_gateway_identity, GatewayIdSource, GatewayIdentityError};
#[cfg(any(test, feature = "test-support"))]
pub use identity::{assert_gateway_id_source_contract, StaticGatewayIdSource};
#[cfg(unix)]
pub use linking_audit::DurableLinkingAudit;
pub use listener::{Accepted, EnrollmentAccept, NativeEnrollmentListener, TcpEnrollmentAccept};
pub use machine_name::HostMachineName;
pub use owner_commands::{InvitationEntropy, InvitationEntropySource, PairingOwnerCommands};
pub use protected::{ProtectedConnection, ProtectedSessions};
pub use registration::{RegisteredInvitation, RegistrationError, RegistrationWorker};
pub use runtime::{
    hex, BeginPairing, CreatedInvitation, GatewayPairing, IntroductionWiring,
    PairingRuntimeDependencies, PairingRuntimeError, PhoneAuthorization, ServerHandshake,
};
pub use tls_stream::{TlsCloser, TlsStream};
