//! An installed app's own conversations, as the owner counts, stops and
//! deletes them through the apps methods, over the conversation service:
//!
//! ```text
//! apps.installed / apps.stop / apps.revokeCredentials / apps.uninstall
//!     ──▶ InstalledApps ──▶ AppConversations (here)
//!         ──▶ ConversationService, as the app's own principal
//!             list ─▶ count, running         (activity)
//!             each running ─▶ stop its turn  (stop_all)
//!             each one ─▶ delete             (erase_all)
//! ```
//!
//! Every call is made as the app's principal, so the conversation access
//! policy admits only conversations the app itself started: the owner's own
//! and another app's are never found here, let alone stopped or deleted.
//! The owner's credential is the surface each command records, so the
//! conversation's own history says who stopped or deleted it.
use std::sync::Arc;

use nessa_auth::application::ports::PortFuture;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::view::ConversationListEntry;
use sha2::{Digest, Sha256};

use super::conversation::conversation_id;
use crate::conversation::application::{ConversationCaller, ConversationService};
use crate::installed_apps::application::{
    AppActivity, AppActor, AppConversations, ConversationsUnavailable,
};

/// The most passes a stop or an erase makes over the app's conversations. One
/// pass finds them all; a later pass only finds one the app started while
/// the last pass ran.
const MAX_PASSES: usize = 4;

/// The most catalogue pages one count reads: far past the most an app may
/// keep (`app_use.limits`), so a count that needs more is refused, never
/// answered short.
const MAX_PAGES: usize = 10_000;

/// Every conversation `caller`'s principal owns, archived ones after the
/// rest, read a catalogue page at a time so none is left out however many
/// it keeps. `Err` when the pass could not be read to its end.
pub(super) async fn every(
    service: &ConversationService,
    caller: &ConversationCaller,
) -> Result<Vec<ConversationListEntry>, ConversationsUnavailable> {
    let mut found = Vec::new();
    for archived in [false, true] {
        let mut cursor = None;
        let mut pages = 0;
        loop {
            pages += 1;
            if pages > MAX_PAGES {
                return Err(ConversationsUnavailable);
            }
            let page = service
                .observe(caller.clone(), archived, cursor)
                .await
                .map_err(|_| ConversationsUnavailable)?;
            found.extend(page.conversations);
            if page.complete {
                break;
            }
            cursor = Some(page.cursor.ok_or(ConversationsUnavailable)?);
        }
    }
    Ok(found)
}

pub(super) struct ServiceAppConversations {
    pub(super) service: Arc<ConversationService>,
}

impl ServiceAppConversations {
    /// The app as the conversation service attributes a command to it.
    fn caller(
        app: &AppActor,
        action_id: String,
    ) -> Result<ConversationCaller, ConversationsUnavailable> {
        Ok(ConversationCaller {
            organization_id: OrganizationId::new(&app.organization_id)
                .map_err(|_| ConversationsUnavailable)?,
            principal_id: PrincipalId::new(&app.principal_id)
                .map_err(|_| ConversationsUnavailable)?,
            surface_id: app.surface_id.clone(),
            action_id,
        })
    }

    /// Every conversation the app keeps, archived ones after the rest.
    async fn listed(
        &self,
        app: &AppActor,
        purpose: &str,
        request_id: &str,
    ) -> Result<Vec<ConversationListEntry>, ConversationsUnavailable> {
        let caller = Self::caller(app, command_key(purpose, request_id, "list"))?;
        every(&self.service, &caller).await
    }

    /// Stop the turn `conversation` is running, if it still is; whether it
    /// was.
    async fn stop_one(
        &self,
        app: &AppActor,
        request_id: &str,
        conversation: &str,
    ) -> Result<bool, ConversationsUnavailable> {
        let id = conversation_id(conversation).map_err(|_| ConversationsUnavailable)?;
        let reader = Self::caller(app, command_key("running", request_id, conversation))?;
        let Some(execution) = self
            .service
            .active_execution(id.clone(), reader)
            .await
            .map_err(|_| ConversationsUnavailable)?
        else {
            return Ok(false);
        };
        // Stopping a turn can start the message queued behind it, and a
        // later pass stops that one too: each execution gets its own key,
        // and a retry of the owner's request stops the same one under the
        // same key.
        let caller = Self::caller(
            app,
            command_key("stop", request_id, &format!("{conversation}\0{execution}")),
        )?;
        let store = self.service.commands().ok_or(ConversationsUnavailable)?;
        self.service
            .stop_command_as(store, id, caller.clone(), caller, execution)
            .await
            .map_err(|_| ConversationsUnavailable)?;
        Ok(true)
    }
}

/// A command key for one step the gateway takes for the owner's
/// `request_id`: a digest, so no request id the app itself sends can equal
/// it, and a retry of the owner's request takes the same step again under
/// the same key.
fn command_key(purpose: &str, request_id: &str, conversation: &str) -> String {
    let digest = Sha256::digest(format!("{purpose}\0{request_id}\0{conversation}"));
    format!("nessa-apps-{purpose}-{}", hex::encode(&digest[..16]))
}

impl AppConversations for ServiceAppConversations {
    fn activity<'a>(
        &'a self,
        app: &'a AppActor,
    ) -> PortFuture<'a, AppActivity, ConversationsUnavailable> {
        Box::pin(async move {
            let request_id = uuid::Uuid::new_v4().to_string();
            let listed = self.listed(app, "activity", &request_id).await?;
            Ok(AppActivity {
                conversations: listed.len() as u64,
                running: listed.iter().filter(|entry| entry.running).count() as u64,
            })
        })
    }

    fn stop_all<'a>(
        &'a self,
        app: &'a AppActor,
        request_id: &'a str,
    ) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            let mut stopped = 0;
            for _ in 0..MAX_PASSES {
                let running: Vec<String> = self
                    .listed(app, "stop", request_id)
                    .await?
                    .into_iter()
                    .filter(|entry| entry.running)
                    .map(|entry| entry.conversation_id)
                    .collect();
                if running.is_empty() {
                    break;
                }
                for conversation in running {
                    if self.stop_one(app, request_id, &conversation).await? {
                        stopped += 1;
                    }
                }
            }
            Ok(stopped)
        })
    }

    fn erase_all<'a>(
        &'a self,
        app: &'a AppActor,
        request_id: &'a str,
    ) -> PortFuture<'a, u64, ConversationsUnavailable> {
        Box::pin(async move {
            let mut erased = 0;
            for _ in 0..MAX_PASSES {
                let listed = self.listed(app, "erase", request_id).await?;
                if listed.is_empty() {
                    return Ok(erased);
                }
                for entry in listed {
                    let id = conversation_id(&entry.conversation_id)
                        .map_err(|_| ConversationsUnavailable)?;
                    let caller = Self::caller(
                        app,
                        command_key("erase", request_id, &entry.conversation_id),
                    )?;
                    // Deleting stops a running turn first.
                    if self
                        .service
                        .delete(id, caller)
                        .await
                        .map_err(|_| ConversationsUnavailable)?
                    {
                        erased += 1;
                    }
                }
            }
            // Still finding new ones: the app is starting them as fast as
            // they go. Its credential is already revoked, so this ends; ask
            // again.
            if self.listed(app, "erase", request_id).await?.is_empty() {
                Ok(erased)
            } else {
                Err(ConversationsUnavailable)
            }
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
