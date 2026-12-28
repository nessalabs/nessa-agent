use std::sync::Arc;

use nessa_auth_ports::application::ports::PortFuture;
use nessa_auth_ports::domain::{OrganizationId, OwnerRef, PrincipalId};

use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use nessa_installed_apps::application::{
    AppActivity, AppActor, AppConversations, AppProjects, AppsCaller, ConversationsUnavailable,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

pub struct ServiceAppConversations(pub Arc<ConversationService>);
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
                .0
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
            self.0.fence_principal(&caller(app, "fence")?).await;
            Ok(())
        })
    }

    fn unfence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async move {
            self.0.unfence_principal(&caller(app, "unfence")?).await;
            Ok(())
        })
    }

    fn stop_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            self.0
                .stop_principal(&caller(app, "stop")?)
                .await
                .map_err(|_| ConversationsUnavailable)
        })
    }

    fn erase_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            self.0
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
            match self.0.channel_owner(&id).await {
                Ok(Some(kept)) => {
                    if let OwnerRef::Person(person) = kept.subject() {
                        caller.principal_id = person.clone();
                    }
                }
                Ok(None) | Err(ConversationError::ChannelNotFound) => {}
                Err(_) => return Err(ConversationsUnavailable),
            }
            self.0
                .delete_app_project(caller, &id, &made_for)
                .await
                .map_err(|_| ConversationsUnavailable)
        })
    }
}
pub struct StartsWith {
    pub agent: AgentId,
    pub model: ConversationModelId,
}

pub trait ProjectDefaults: Send + Sync {
    fn now(&self) -> Option<StartsWith>;
}

pub trait StartProjects: Send + Sync {
    fn now(&self) -> Option<Box<dyn AppProjects>>;
}

pub struct ServiceProjects {
    pub service: Arc<ConversationService>,
    pub defaults: Arc<dyn ProjectDefaults>,
}

impl StartProjects for ServiceProjects {
    fn now(&self) -> Option<Box<dyn AppProjects>> {
        let StartsWith { agent, model } = self.defaults.now()?;
        Some(Box::new(ServiceAppProjects {
            service: self.service.clone(),
            agent,
            model,
        }))
    }
}

struct ServiceAppProjects {
    service: Arc<ConversationService>,
    agent: AgentId,
    model: ConversationModelId,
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
#[path = "../../tests/unit/app_projects.rs"]
mod tests;
