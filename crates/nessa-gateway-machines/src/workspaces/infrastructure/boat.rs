//! Boat's VMs through the workspace SDK: `CloudMachines` keeps the rules about
//! a machine's key, `BoatCloud` asks Boat.
use crate::workspaces::{
    application::BoxCloud,
    domain::{BoatConnection, CloudConnection, Failure, MadeFrom, PublicOrigin},
};
use async_trait::async_trait;
use std::{sync::Arc, time::Duration};
use workspace_sdk::{
    boat_client::{Api, ClientConfig},
    domain::machines::{Lifetime, MachineError, MachineRequest},
    ports::{IMachines, IRetiredKeys},
    providers::{
        boat_machines::{
            BoatCloud, BoatMachines, Budget, IMachineEvents, MachineEvent, MachineFailure,
            StopCause,
        },
        CloudMachines,
    },
};

/// How long making a VM ready may take: waiting out a stop still in
/// progress, resuming it and waiting for it, with both checks.
const READY_BUDGET: Duration = Duration::from_secs(85);
pub(super) const WHOLE_BUDGET: Duration = Duration::from_secs(180);
/// Boat's size for every VM.
const MACHINE_TYPE: &str = "small";
/// Nessa makes VMs only in its own environment.
const ENVIRONMENT: &str = "nessa";

pub struct BoatProvider {
    pub api_base: String,
    pub image: Option<&'static str>,
    pub retired: Arc<dyn IRetiredKeys>,
}
impl BoatProvider {
    fn account(&self, connection: &BoatConnection) -> Result<BoatMachines, Failure> {
        let token = std::str::from_utf8(connection.account.token.as_slice())
            .map_err(|_| Failure::InvalidInput)?;
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut config = ClientConfig::new(token)
            .map_err(|_| Failure::InvalidInput)?
            .with_base_path(&self.api_base)
            .map_err(|_| Failure::InvalidInput)?
            .with_connect_timeout(Duration::from_secs(10))
            .with_request_timeout(Duration::from_secs(45));
        config.max_response_bytes = 4 * 1024 * 1024;
        let api = Api::new(config).map_err(|_| Failure::Provider)?;
        Ok(BoatMachines::for_account(api, Arc::new(MachineLog))
            .map_err(|_| Failure::Provider)?
            .with_budget(Budget::new(READY_BUDGET).map_err(|_| Failure::Provider)?))
    }
}

#[async_trait]
impl BoxCloud for BoatProvider {
    async fn validate(&self, connection: &CloudConnection) -> Result<(), Failure> {
        let made_from = self.new_box(connection);
        if made_from.environment != ENVIRONMENT {
            return Err(Failure::EnvironmentUnavailable);
        }
        let request = MachineRequest::builder(&made_from.template, Lifetime::Unlimited)
            .build()
            .map_err(failure)?;
        self.machines(connection, &made_from)
            .map_err(failure)?
            .prepare(&request)
            .await
            .map_err(failure)
    }

    fn machines(
        &self,
        connection: &CloudConnection,
        made_from: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError> {
        if made_from.environment != ENVIRONMENT {
            return Err(MachineError::EnvironmentUnavailable);
        }
        let account = self
            .account(boat(connection)?)
            .map_err(|_| MachineError::InvalidInput)?;
        let cloud = BoatCloud::new(account, &*made_from.environment, MACHINE_TYPE)?;
        let machines = CloudMachines::builder(cloud, self.retired.clone())
            .budget(WHOLE_BUDGET)
            .build()?;
        Ok(Arc::new(machines))
    }

    fn new_box(&self, connection: &CloudConnection) -> MadeFrom {
        connection.new_box(self.image)
    }

    async fn publish(
        &self,
        connection: &CloudConnection,
        id: &str,
        port: u16,
    ) -> Result<Option<PublicOrigin>, MachineError> {
        // Boat's `https://<subdomain>-<port>.on.boat.dev`: the same address
        // every time it is asked for this VM and port.
        let address = self
            .account(boat(connection)?)
            .map_err(|_| MachineError::InvalidInput)?
            .publish(id, port)
            .await
            .map_err(|failure| {
                tracing::warn!(kind = failure.kind(), "Boat did not publish a box's port");
                match failure {
                    MachineFailure::Unauthorized => MachineError::Unauthorized,
                    MachineFailure::Missing => MachineError::Missing,
                    _ => MachineError::Provider,
                }
            })?;
        boat_origin(address.authority())
            .map(Some)
            .map_err(|_| MachineError::Provider)
    }
}

fn boat(connection: &CloudConnection) -> Result<&BoatConnection, MachineError> {
    match connection {
        CloudConnection::Boat(connection) => Ok(connection),
        CloudConnection::Agent37(_) => Err(MachineError::InvalidInput),
    }
}

fn failure(error: MachineError) -> Failure {
    match error {
        MachineError::InvalidInput => Failure::InvalidInput,
        MachineError::Missing => Failure::Missing,
        MachineError::EnvironmentUnavailable => Failure::EnvironmentUnavailable,
        _ => Failure::Provider,
    }
}

/// What the SDK's machines tell Nessa's logs. Stops Nessa asked for are
/// recorded by its own recovery audit; one the SDK made itself, putting
/// back a VM it woke and could not use, is logged here.
struct MachineLog;
impl IMachineEvents for MachineLog {
    fn record(&self, event: MachineEvent) {
        match event {
            MachineEvent::ReceiptRejected(diagnostic) => tracing::warn!(
                target: "nessa_server::workspaces::admission",
                stage = diagnostic.stage.name(),
                scope = diagnostic.scope,
                field = diagnostic.field,
                problem = diagnostic.problem,
                observed_type = diagnostic.observed_type,
                "Boat receipt rejected"
            ),
            MachineEvent::CredentialWipePending { startup_phase } => tracing::warn!(
                target: "nessa_server::workspaces::admission",
                startup_phase,
                "Boat VM still wiping inherited credentials"
            ),
            MachineEvent::StopAnswered {
                vm, cause, failure, ..
            } if !matches!(cause, StopCause::Idle | StopCause::Closed) => tracing::warn!(
                target: "nessa_server::workspaces::admission",
                vm,
                cause = cause.as_str(),
                failure,
                "Boat VM stopped after it could not be used"
            ),
            _ => {}
        }
    }
}

/// Boat serves a published port only under this domain.
const BOAT_HOSTED_DOMAIN: &str = ".on.boat.dev";

/// The origin Boat named, taken only when it is a host under Boat's own
/// hosting domain on the default port. Desktop sends the box's credential
/// wherever this points, so an answer naming any other host (or a port, or
/// an address inside this network) is not used.
fn boat_origin(authority: &str) -> Result<PublicOrigin, Failure> {
    let host = authority.to_ascii_lowercase();
    let label = host
        .strip_suffix(BOAT_HOSTED_DOMAIN)
        .ok_or(Failure::InvalidInput)?;
    if label.is_empty() || label.contains(['.', ':']) || label.starts_with('-') {
        return Err(Failure::InvalidInput);
    }
    PublicOrigin::secure(&host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_host_under_boats_hosting_domain_is_taken() {
        assert_eq!(
            boat_origin("Box-1a2b-7420.on.boat.dev")
                .unwrap()
                .websocket_url(),
            "wss://box-1a2b-7420.on.boat.dev"
        );
        for refused in [
            "evil.example",
            "on.boat.dev",
            ".on.boat.dev",
            "a.b.on.boat.dev",
            "box-7420.on.boat.dev:8443",
            "box-7420.on.boat.dev.evil.example",
            "127.0.0.1",
            "-x.on.boat.dev",
            "evilon.boat.dev",
        ] {
            assert!(boat_origin(refused).is_err(), "{refused} was taken");
        }
    }
}
