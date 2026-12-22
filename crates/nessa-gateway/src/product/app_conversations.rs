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
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};

use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationService,
};
use crate::conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use crate::installed_apps::application::{
    AppActivity, AppActor, AppConversations, AppProjects, AppsCaller, ConversationsUnavailable,
};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};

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

    fn remove_project<'a>(
        &'a self,
        owner: &'a AppsCaller,
        app: &'a AppActor,
        request_id: String,
        project: String,
    ) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            let asking =
                PrincipalId::new(&owner.principal_id).map_err(|_| ConversationsUnavailable)?;
            let mut caller = caller_as(owner, &asking, &request_id)?;
            let made_for =
                PrincipalId::new(&app.principal_id).map_err(|_| ConversationsUnavailable)?;
            let id = ChannelId::new(&project).map_err(|_| ConversationsUnavailable)?;
            match self.service.channel_owner(&id).await {
                Ok(Some(kept)) => {
                    if let OwnerRef::Person(person) = kept.subject() {
                        caller.principal_id = person.clone();
                    }
                }
                Ok(None) | Err(ConversationError::ChannelNotFound) => {}
                Err(_) => return Err(ConversationsUnavailable),
            }
            self.service
                .delete_app_project(caller, &id, &made_for)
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

pub(super) struct ServiceAppProjects {
    service: Arc<ConversationService>,
    agent: AgentId,
    model: ConversationModelId,
}

pub(super) struct ProjectDefaults {
    pub(super) agent: String,
    pub(super) model: String,
}

pub(super) fn projects(
    state: &super::state::ProductRouteState,
    defaults: ProjectDefaults,
) -> Option<ServiceAppProjects> {
    let agent = AgentId::parse(&defaults.agent)?;
    state.agents.gateway_catalog.current().agents().get(agent)?;
    Some(ServiceAppProjects {
        service: Arc::clone(state.conversation.service.as_ref()?),
        agent,
        model: ConversationModelId::new(defaults.model).ok()?,
    })
}

fn caller_as(
    owner: &AppsCaller,
    principal: &PrincipalId,
    request_id: &str,
) -> Result<ConversationCaller, ConversationsUnavailable> {
    Ok(ConversationCaller {
        organization_id: OrganizationId::new(&owner.organization_id)
            .map_err(|_| ConversationsUnavailable)?,
        principal_id: principal.clone(),
        surface_id: owner.credential_id.clone(),
        action_id: request_id.to_owned(),
        person: None,
    })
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
            let person = PrincipalId::new(&app.acts_for).map_err(|_| ConversationsUnavailable)?;
            let caller = caller_as(owner, &person, &request_id)?;
            let made_for =
                PrincipalId::new(&app.principal_id).map_err(|_| ConversationsUnavailable)?;
            if let Some(kept) = self
                .service
                .channel_by_request(&caller.owner(), &request_id)
                .await
                .map_err(|_| ConversationsUnavailable)?
            {
                return if kept.made_for_app() == Some(&made_for) {
                    Ok(kept.id().as_str().to_owned())
                } else {
                    Err(ConversationsUnavailable)
                };
            }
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
                made_for: Some(made_for),
            };
            let made = self
                .service
                .create_channel(caller.clone(), caller.owner(), request_id, request)
                .await
                .map_err(|_| ConversationsUnavailable)?;
            Ok(made.id().as_str().to_owned())
        })
    }
}

#[cfg(test)]
#[path = "../../tests/product/app_projects.rs"]
mod tests;
