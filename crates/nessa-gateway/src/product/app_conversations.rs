//! An installed app's own conversations, as the owner counts, stops and
//! deletes them through the apps methods, over the conversation service:
//!
//! ```text
//! apps.installed / apps.stop / apps.revokeCredentials / apps.uninstall
//!     ──▶ InstalledApps ──▶ AppConversations (here)
//!         ──▶ ConversationService, as the app's own principal
//!             principal_activity                  (activity)
//!             fence_principal / unfence_principal (fence, unfence)
//!             stop_principal                      (stop_all)
//!             delete_principal                    (erase_all)
//! ```
//!
//! Each answer is the service's own, decided where the app's work takes
//! effect; this adapter only names the app. Every call is made as the
//! app's principal, so only conversations the app itself started are ever
//! found: the owner's own and another app's never are. The owner's
//! credential is the surface each command records, so the conversation's
//! own history says who stopped or deleted it.
use std::sync::Arc;

use nessa_auth::application::ports::PortFuture;
use nessa_auth::domain::{OrganizationId, PrincipalId};

use crate::conversation::application::{
    ConversationCaller, ConversationService, RequestedConversation,
};
use crate::conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use crate::installed_apps::application::{
    AppActivity, AppActor, AppConversations, AppProjects, AppsCaller, ConversationsUnavailable,
};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId,
};
use nessa_protocol::product::generated::AppProjectDefaults;
use sha2::{Digest, Sha256};

pub(super) struct ServiceAppConversations {
    pub(super) service: Arc<ConversationService>,
}

/// The app as the conversation service attributes a command to it, under a
/// fresh action of the owner's, named for `purpose`.
fn caller(app: &AppActor, purpose: &str) -> Result<ConversationCaller, ConversationsUnavailable> {
    Ok(ConversationCaller {
        organization_id: OrganizationId::new(&app.organization_id)
            .map_err(|_| ConversationsUnavailable)?,
        principal_id: PrincipalId::new(&app.principal_id).map_err(|_| ConversationsUnavailable)?,
        surface_id: app.surface_id.clone(),
        action_id: format!("nessa-apps-{purpose}-{}", uuid::Uuid::new_v4().simple()),
        person: None,
    })
}

impl AppConversations for ServiceAppConversations {
    fn activity<'a>(
        &'a self,
        app: &'a AppActor,
    ) -> PortFuture<'a, AppActivity, ConversationsUnavailable> {
        Box::pin(async move {
            let found = self
                .service
                .principal_activity(&caller(app, "activity")?)
                .await
                .map_err(|_| ConversationsUnavailable)?;
            Ok(AppActivity {
                conversations: found.kept,
                running: found.busy,
            })
        })
    }

    fn fence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async move {
            self.service.fence_principal(&caller(app, "fence")?).await;
            Ok(())
        })
    }

    fn unfence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async move {
            self.service
                .unfence_principal(&caller(app, "unfence")?)
                .await;
            Ok(())
        })
    }

    fn stop_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            self.service
                .stop_principal(&caller(app, "stop")?)
                .await
                .map_err(|_| ConversationsUnavailable)
        })
    }

    fn erase_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            self.service
                .delete_principal(&caller(app, "erase")?)
                .await
                .map_err(|_| ConversationsUnavailable)
        })
    }
}

/// The app conversations this gateway can reach, when it runs any.
pub(super) fn of(state: &super::state::ProductRouteState) -> Option<ServiceAppConversations> {
    state
        .conversation
        .service
        .as_ref()
        .map(|service| ServiceAppConversations {
            service: Arc::clone(service),
        })
}

/// Where an app's setup makes its project and its own conversation, over
/// the conversation service: the project as the owner's, the conversation
/// as the app's own. Each is made under the request id the setup derived
/// from the install, so a step run twice finds what the first made.
pub(super) struct ServiceAppProjects {
    service: Arc<ConversationService>,
    agent: AgentId,
    model: ConversationModelId,
}

/// The project maker this gateway can reach, starting projects on
/// `defaults`, when it runs conversations and the agent is one it offers.
pub(super) fn projects(
    state: &super::state::ProductRouteState,
    defaults: AppProjectDefaults,
) -> Option<ServiceAppProjects> {
    let agent = AgentId::parse(&defaults.agent)?;
    state.agents.gateway_catalog.current().agents().get(agent)?;
    Some(ServiceAppProjects {
        service: Arc::clone(state.conversation.service.as_ref()?),
        agent,
        model: ConversationModelId::new(defaults.model).ok()?,
    })
}

fn owner_caller(
    owner: &AppsCaller,
    request_id: &str,
) -> Result<ConversationCaller, ConversationsUnavailable> {
    Ok(ConversationCaller {
        organization_id: OrganizationId::new(&owner.organization_id)
            .map_err(|_| ConversationsUnavailable)?,
        principal_id: PrincipalId::new(&owner.principal_id)
            .map_err(|_| ConversationsUnavailable)?,
        surface_id: owner.credential_id.clone(),
        action_id: request_id.to_owned(),
        person: None,
    })
}

fn conversation_for(request_id: &str) -> Result<ConversationId, ConversationsUnavailable> {
    let digest: [u8; 32] = Sha256::digest(request_id.as_bytes()).into();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    ConversationId::new(&uuid::Uuid::from_bytes(bytes).to_string())
        .map_err(|_| ConversationsUnavailable)
}

impl AppProjects for ServiceAppProjects {
    fn make_project<'a>(
        &'a self,
        owner: &'a AppsCaller,
        app: &'a AppActor,
        request_id: String,
        name: String,
    ) -> PortFuture<'a, String, ConversationsUnavailable> {
        Box::pin(async move {
            let caller = owner_caller(owner, &request_id)?;
            let request = ChannelRequest {
                name: ChannelName::new(&name).map_err(|_| ConversationsUnavailable)?,
                folder: None,
                defaults: ChannelDefaults {
                    agent: self.agent,
                    model: self.model.clone(),
                    mode: ConversationApprovalMode::Auto,
                },
                notes: ChannelNotes::new("").map_err(|_| ConversationsUnavailable)?,
                resources: ChannelResources::new(Vec::new())
                    .map_err(|_| ConversationsUnavailable)?,
                coordinator_on: false,
                twin_of: None,
                made_for: Some(
                    PrincipalId::new(&app.principal_id).map_err(|_| ConversationsUnavailable)?,
                ),
            };
            let made = self
                .service
                .create_channel(caller.clone(), caller.owner(), request_id, request)
                .await
                .map_err(|_| ConversationsUnavailable)?;
            Ok(made.id().as_str().to_owned())
        })
    }

    fn make_conversation<'a>(
        &'a self,
        app: &'a AppActor,
        request_id: String,
        project: String,
    ) -> PortFuture<'a, String, ConversationsUnavailable> {
        Box::pin(async move {
            let mut caller = caller(app, "setup")?;
            caller.action_id = request_id.clone();
            let id = conversation_for(&request_id)?;
            let store = self.service.commands().ok_or(ConversationsUnavailable)?;
            let requested = RequestedConversation {
                agent: None,
                model: None,
                approval_mode: Some(ConversationApprovalMode::Auto),
                environment: None,
                channel: Some(ChannelId::new(&project).map_err(|_| ConversationsUnavailable)?),
                fork: false,
            };
            self.service
                .create_command(store, id.clone(), caller, requested)
                .await
                .map_err(|_| ConversationsUnavailable)?;
            Ok(id.to_string())
        })
    }
}
