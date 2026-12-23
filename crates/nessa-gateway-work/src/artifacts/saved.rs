use std::sync::Arc;

use async_trait::async_trait;
use nessa_artifacts::application::Written;
use nessa_conversation::application::{
    error_code, AppArtifactSave, ConversationCaller, ConversationError, ConversationService,
    RequestedConversation,
};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{ArtifactSaveParams, ArtifactSaveResult};
use nessa_protocol::product::methods::{ArtifactSave, ArtifactSaveError};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::malformed;
use crate::chat_refusals::{refused, told_of_an_opened_chat, ChatFailed};

pub struct SavedFile {
    pub chat: ConversationId,
    pub opens: ConversationCaller,
    pub project: Option<ChannelId>,
    pub signs: ConversationCaller,
    pub file: AppArtifactSave,
}

#[async_trait]
pub trait AppSaves: Send + Sync {
    async fn save(&self, saved: SavedFile) -> Result<Written, ChatFailed>;
}

pub struct ServiceAppSaves(pub Arc<ConversationService>);

#[async_trait]
impl AppSaves for ServiceAppSaves {
    async fn save(&self, saved: SavedFile) -> Result<Written, ChatFailed> {
        let asked = RequestedConversation {
            agent: None,
            model: None,
            approval_mode: Some(ConversationApprovalMode::Auto),
            environment: None,
            channel: saved.project,
            fork: false,
        };
        self.0
            .save_for_app_in_chat(saved.chat, saved.opens, asked, saved.signs, saved.file)
            .await
            .map_err(ConversationError::from)
            .flatten()
            .map_err(|error| ChatFailed {
                code: error_code(&error),
                remote: None,
                nothing_happened: false,
            })
    }
}

pub struct SavedArea {
    pub saves: Option<Arc<dyn AppSaves>>,
}

impl SavedArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<ArtifactSave, _>(&Arc::new(self))
    }
}

told_of_an_opened_chat! {
    ArtifactSaveError {
        AppLimitReached Revoked CapabilitiesRefused SubmissionConflict SubmissionUnresolved
        IdempotencyConflict StaleVersion ReplaceRequired NotADocument VersionCap Quota
    }
}

#[async_trait]
impl Handle<ArtifactSave> for SavedArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactSaveParams,
    ) -> Result<ArtifactSaveResult, Refused<ArtifactSaveError>> {
        let AdmittedAs::App { app, person, .. } = caller.admitted_as() else {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        };
        let saves = self
            .saves
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let file = AppArtifactSave {
            app: app.clone(),
            person: person.clone(),
            name: params.name,
            media_type: params.media_type,
            content: params.content.into_bytes(),
        };
        file.checked().map_err(|_| malformed())?;
        let project = (params.project_id != ChannelId::DEFAULT)
            .then(|| ChannelId::new(&params.project_id))
            .transpose()
            .map_err(|_| malformed())?;
        let chat = chat_of(caller, &params.request_id)?;
        let saved = SavedFile {
            opens: ConversationCaller::signed_in(caller.session(), opening(&chat)),
            signs: ConversationCaller::signed_in(caller.session(), params.request_id.clone()),
            chat: chat.clone(),
            project,
            file,
        };
        let written = saves.save(saved).await.map_err(refused)?;
        Ok(ArtifactSaveResult {
            request_id: params.request_id,
            conversation_id: chat.to_string(),
            artifact_id: written.id.to_string(),
            version: u64::from(written.version),
        })
    }
}

fn chat_of<E>(caller: &Caller, request_id: &str) -> Result<ConversationId, Refused<E>> {
    let (organization, app) = (caller.organization().as_str(), caller.principal().as_str());
    let asked = format!("artifact.save\n{organization}\n{app}\n{request_id}");
    let mut id = [0u8; 16];
    id.copy_from_slice(&Sha256::digest(asked.as_bytes())[..16]);
    ConversationId::new(&Uuid::from_bytes(id).to_string())
        .map_err(|_| Refused::Shared(SharedRefusal::Unavailable))
}

fn opening(chat: &ConversationId) -> String {
    format!("artifact-save-chat-{chat}")
}
