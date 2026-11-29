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
    AppActivity, AppActor, AppConversations, Cleaned, ConversationsUnavailable,
};

/// The most passes a stop or an erase makes over the app's conversations. One
/// pass finds them all; a later pass finds one the app started while the
/// last pass ran, or a turn still settling after its stop.
const MAX_PASSES: usize = 8;

/// How long a stop waits between passes: a turn asked to stop ends once its
/// agent answers the cancel, a moment after the stop is accepted.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(250);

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

    /// Stop the turn `conversation` is running, if it still is, and add it
    /// to `cleaned`: a turn asked again while it settles is the same turn,
    /// counted once.
    async fn stop_one(
        &self,
        app: &AppActor,
        request_id: &str,
        conversation: &str,
        cleaned: &mut Cleaned,
    ) -> Result<(), ConversationsUnavailable> {
        let id = conversation_id(conversation).map_err(|_| ConversationsUnavailable)?;
        let reader = Self::caller(app, command_key("running", request_id, conversation))?;
        let Some(execution) = self
            .service
            .active_execution(id.clone(), reader)
            .await
            .map_err(|_| ConversationsUnavailable)?
        else {
            return Ok(());
        };
        // Stopping a turn can start the message queued behind it, and a
        // later pass stops that one too: each execution gets its own key,
        // and a retry of the owner's request stops the same one under the
        // same key.
        let turn = format!("{conversation}\0{execution}");
        let caller = Self::caller(app, command_key("stop", request_id, &turn))?;
        let store = self.service.commands().ok_or(ConversationsUnavailable)?;
        self.service
            .stop_command_as(store, id, caller.clone(), caller, execution)
            .await
            .map_err(|_| ConversationsUnavailable)?;
        cleaned.done.insert(turn);
        Ok(())
    }

    /// The conversations the app keeps that are running now.
    async fn running(
        &self,
        app: &AppActor,
        request_id: &str,
    ) -> Result<Vec<String>, ConversationsUnavailable> {
        Ok(self
            .listed(app, "stop", request_id)
            .await?
            .into_iter()
            .filter(|entry| entry.running)
            .map(|entry| entry.conversation_id)
            .collect())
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
        cleaned: &'a mut Cleaned,
    ) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async move {
            for pass in 0..MAX_PASSES {
                let running = self.running(app, request_id).await?;
                if running.is_empty() {
                    return Ok(());
                }
                if pass > 0 {
                    crate::timer::clock::sleep(SETTLE).await;
                }
                for conversation in running {
                    self.stop_one(app, request_id, &conversation, cleaned)
                        .await?;
                }
            }
            // A turn that has not ended is not stopped yet: ask again.
            if self.running(app, request_id).await?.is_empty() {
                Ok(())
            } else {
                Err(ConversationsUnavailable)
            }
        })
    }

    fn erase_all<'a>(
        &'a self,
        app: &'a AppActor,
        request_id: &'a str,
        cleaned: &'a mut Cleaned,
    ) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async move {
            for _ in 0..=MAX_PASSES {
                // A conversation whose delete began but did not finish is
                // listed no more, so what was selected is kept, and its
                // delete is asked again until it finishes.
                let listed = self.listed(app, "erase", request_id).await?;
                cleaned
                    .selected
                    .extend(listed.into_iter().map(|entry| entry.conversation_id));
                let left: Vec<String> = cleaned
                    .selected
                    .difference(&cleaned.done)
                    .cloned()
                    .collect();
                if left.is_empty() {
                    return Ok(());
                }
                for conversation in left {
                    let id =
                        conversation_id(&conversation).map_err(|_| ConversationsUnavailable)?;
                    let caller =
                        Self::caller(app, command_key("erase", request_id, &conversation))?;
                    // Deleting stops a running turn first. A repeat finishes
                    // what an earlier delete began.
                    self.service
                        .delete(id, caller)
                        .await
                        .map_err(|_| ConversationsUnavailable)?;
                    cleaned.done.insert(conversation);
                }
            }
            // Still finding new ones: the app is starting them as fast as
            // they go. Its credential is already revoked, so this ends; ask
            // again.
            Err(ConversationsUnavailable)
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
