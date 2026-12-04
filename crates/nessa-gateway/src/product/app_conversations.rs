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

use crate::conversation::application::{ConversationCaller, ConversationService};
use crate::installed_apps::application::{
    AppActivity, AppActor, AppConversations, ConversationsUnavailable,
};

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
