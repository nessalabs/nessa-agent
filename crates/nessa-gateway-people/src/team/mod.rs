mod connectors;
mod github;
mod profiles;
mod refusals;
mod registry;
mod sign_ins;
mod wire;

use std::sync::Arc;

use nessa_auth::application::ports::{AccessAdmission, AccessHold, AccessReader, Clock};
use nessa_auth::application::session::ReadCurrentSession;
use nessa_auth::domain::MembershipRole;
use nessa_contract_people::methods::{
    AgentProfilesAddConnector, AgentProfilesDelete, AgentProfilesList,
    AgentProfilesRemoveConnector, AgentProfilesSave, ConnectorsAuthorize, ConnectorsCreate,
    ConnectorsDelete, ConnectorsList, ConnectorsRevoke, GithubAppGet, GithubAppRegister,
};
use nessa_conversation::application::{ConversationCaller, RegistryCaller};
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};

pub use github::{OrganizationApp, RegisteredApp, TeamGithub};
use refusals::FromTeam;
pub use registry::TeamRegistry;
pub use sign_ins::ConnectorSignIns;

pub trait OfferedModels: Send + Sync {
    fn offers(&self, agent: AgentId, model: &str) -> Option<bool>;
}

pub struct TeamArea {
    pub registry: Option<Arc<dyn TeamRegistry>>,
    pub access: Arc<dyn AccessReader>,
    pub admission: Option<Arc<dyn AccessAdmission>>,
    pub models: Arc<dyn OfferedModels>,
    pub sign_ins: Option<Arc<dyn ConnectorSignIns>>,
    pub github: Option<Arc<dyn TeamGithub>>,
    pub clock: Arc<dyn Clock>,
}

struct Asking {
    caller: ConversationCaller,
    role: MembershipRole,
}

impl Asking {
    fn who(&self) -> RegistryCaller<'_> {
        RegistryCaller {
            caller: &self.caller,
            role: self.role,
        }
    }
}

impl TeamArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AgentProfilesList, _>(&area)
            .on::<AgentProfilesSave, _>(&area)
            .on::<AgentProfilesDelete, _>(&area)
            .on::<AgentProfilesAddConnector, _>(&area)
            .on::<AgentProfilesRemoveConnector, _>(&area)
            .on::<ConnectorsList, _>(&area)
            .on::<ConnectorsCreate, _>(&area)
            .on::<ConnectorsDelete, _>(&area)
            .on::<ConnectorsAuthorize, _>(&area)
            .on::<ConnectorsRevoke, _>(&area)
            .on::<GithubAppGet, _>(&area)
            .on::<GithubAppRegister, _>(&area)
    }

    fn registry<E: FromTeam>(&self) -> Result<&dyn TeamRegistry, Refused<E>> {
        let registry = self.registry.as_deref();
        registry.ok_or(Refused::nothing_done(E::UNAVAILABLE))
    }

    async fn asking<E: FromTeam>(&self, caller: &Caller) -> Result<Asking, Refused<E>> {
        let read = ReadCurrentSession {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        };
        let now = read.execute(caller.session()).await;
        let now = now.map_err(|_| Refused::nothing_done(E::UNAVAILABLE))?;
        Ok(Asking {
            caller: ConversationCaller::signed_in(caller.session(), caller.frame().to_owned()),
            role: now.membership.role(),
        })
    }

    async fn membership_held<E: FromTeam>(
        &self,
        caller: &Caller,
    ) -> Result<AccessHold, Refused<E>> {
        let unavailable = || Refused::nothing_done(E::UNAVAILABLE);
        let admission = self.admission.as_ref().ok_or_else(unavailable)?;
        let held = admission.hold(caller.credential()).await;
        held.map_err(|_| unavailable())
    }
}

fn initiator(caller: &Caller) -> String {
    format!("principal:{}", caller.principal().as_str())
}

fn id_entropy(caller: &Caller, kind: &str, request: &str) -> [u8; 10] {
    let digest = Sha256::new()
        .chain_update(caller.organization().as_str().as_bytes())
        .chain_update([0])
        .chain_update(caller.principal().as_str().as_bytes())
        .chain_update([0])
        .chain_update(kind.as_bytes())
        .chain_update([0])
        .chain_update(request.as_bytes())
        .finalize();
    let mut entropy = [0u8; 10];
    entropy.copy_from_slice(&digest[..10]);
    entropy
}

fn well_formed<T, E>(value: Option<T>) -> Result<T, Refused<E>> {
    value.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}
