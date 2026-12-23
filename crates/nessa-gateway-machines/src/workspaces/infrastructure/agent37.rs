//! Agent37's VMs through the workspace SDK: `CloudMachines` keeps the rules
//! about a machine's key, `Agent37Cloud` asks Agent37 and connects over its
//! authenticated SSH tunnel.
use super::boat::WHOLE_BUDGET;
use crate::workspaces::{
    application::BoxCloud,
    domain::{Agent37Account, CloudConnection, Failure, MadeFrom, PublicOrigin},
};
use async_trait::async_trait;
use std::{sync::Arc, time::Duration};
use workspace_sdk::{
    domain::machines::{Lifetime, MachineError, MachineRequest},
    ports::{IMachines, IRetiredKeys},
    providers::{
        agent37::{
            Agent37Cloud, Agent37Config, Agent37Failure, Agent37Identity, Agent37Machines, ApiKey,
        },
        CloudMachines,
    },
};

/// How long making a VM ready may take: a start or wake, and the wait for it
/// to run.
const READY_BUDGET: Duration = Duration::from_secs(85);

pub struct Agent37Provider {
    /// Another API and tunnel, for tests; Agent37's own when `None`.
    pub endpoints: Option<(String, String)>,
    pub retired: Arc<dyn IRetiredKeys>,
}
impl Agent37Provider {
    fn config(&self, account: &Agent37Account) -> Result<Agent37Config, Failure> {
        let key = std::str::from_utf8(account.key.as_slice()).map_err(|_| Failure::InvalidInput)?;
        let config = Agent37Config::new(ApiKey::new(key).map_err(|_| Failure::InvalidInput)?);
        match &self.endpoints {
            None => Ok(config),
            Some((api, tunnel)) => config
                .with_api_base(api)
                .and_then(|config| config.with_tunnel(tunnel))
                .map_err(|_| Failure::InvalidInput),
        }
    }

    fn account(&self, account: &Agent37Account) -> Result<Agent37Machines, Failure> {
        Ok(Agent37Machines::new(self.config(account)?)
            .map_err(|_| Failure::Provider)?
            .with_budget(READY_BUDGET))
    }
}

/// Enrolls this install in an Agent37 workspace: an SSH key made now with
/// the system's `ssh-keygen`, and the template release this build pins.
pub struct SdkAgent37Enrollment {
    /// The release new VMs are made from; `None` when this build has none.
    pub template: Option<&'static str>,
}
#[async_trait]
impl crate::workspaces::application::Agent37Enrollment for SdkAgent37Enrollment {
    async fn connection(
        &self,
        mut key: zeroize::Zeroizing<String>,
    ) -> Result<crate::workspaces::domain::Agent37Connection, Failure> {
        let template = self.template.ok_or(Failure::WorkerUnavailable)?;
        let identity = Agent37Identity::generate("nessa")
            .await
            .map_err(|_| Failure::Provider)?;
        crate::workspaces::domain::Agent37Connection::new(
            // Moved out, so no copy is left unwiped; the wrapper wipes
            // the empty string left behind.
            std::mem::take(&mut *key),
            identity.private_key().to_vec(),
            identity.public_key().into(),
            template.into(),
        )
    }
}

fn agent37(connection: &CloudConnection) -> Result<&Agent37Account, MachineError> {
    match connection {
        CloudConnection::Agent37(connection) => Ok(&connection.account),
        CloudConnection::Boat(_) => Err(MachineError::InvalidInput),
    }
}

fn identity(account: &Agent37Account) -> Result<Agent37Identity, Failure> {
    Agent37Identity::new(account.ssh_private.as_slice().to_vec(), &account.ssh_public)
        .map_err(|_| Failure::InvalidInput)
}

#[async_trait]
impl BoxCloud for Agent37Provider {
    async fn validate(&self, connection: &CloudConnection) -> Result<(), Failure> {
        let account = agent37(connection).map_err(failure)?;
        // One key for the install, registered for the whole workspace;
        // registering it again is accepted.
        self.account(account)?
            .register(&identity(account)?, "nessa")
            .await
            .map_err(not_registered)?;
        let made_from = self.new_box(connection);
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
        _made_from: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError> {
        let account = agent37(connection)?;
        let machines = self
            .account(account)
            .map_err(|_| MachineError::InvalidInput)?;
        let identity = identity(account).map_err(|_| MachineError::InvalidInput)?;
        let cloud = Agent37Cloud::new(machines).with_identity(Arc::new(identity));
        let machines = CloudMachines::builder(cloud, self.retired.clone())
            .budget(WHOLE_BUDGET)
            .build()?;
        Ok(Arc::new(machines))
    }

    fn new_box(&self, connection: &CloudConnection) -> MadeFrom {
        connection.new_box(None)
    }

    /// Agent37's own tunnel to an instance needs the account's API key, so
    /// no client of a box could open it: Agent37 has no address to give.
    async fn publish(
        &self,
        _connection: &CloudConnection,
        _id: &str,
        _port: u16,
    ) -> Result<Option<PublicOrigin>, MachineError> {
        Ok(None)
    }
}

fn not_registered(failure: Agent37Failure) -> Failure {
    match failure {
        Agent37Failure::InvalidInput => Failure::InvalidInput,
        Agent37Failure::Unauthorized | Agent37Failure::Funds => Failure::EnvironmentUnavailable,
        Agent37Failure::Missing => Failure::Missing,
        _ => Failure::Provider,
    }
}

fn failure(error: MachineError) -> Failure {
    match error {
        MachineError::InvalidInput => Failure::InvalidInput,
        MachineError::Unauthorized | MachineError::Funds | MachineError::EnvironmentUnavailable => {
            Failure::EnvironmentUnavailable
        }
        MachineError::Missing => Failure::Missing,
        _ => Failure::Provider,
    }
}
