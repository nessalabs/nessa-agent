use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactName;
use nessa_artifacts::application::Arranged;
use nessa_artifacts::domain::Place;
use nessa_contract_work::methods::{
    ArtifactCreate, ArtifactCreateError, ArtifactDelete, ArtifactDeleteError, ArtifactLink,
    ArtifactLinkError, ArtifactMove, ArtifactMoveError, ArtifactOpened, ArtifactOpenedError,
    ArtifactRename, ArtifactRenameError, ArtifactUnlink, ArtifactUnlinkError,
};
use nessa_contract_work::shapes::{
    ArtifactCreateParams, ArtifactDeleteParams, ArtifactLinkParams, ArtifactMoveParams,
    ArtifactOpenedParams, ArtifactOpenedResult, ArtifactPlacement, ArtifactRenameParams,
    LibraryChangeResult,
};
use nessa_conversation::application::{ArtifactReach, CommentReader, LibraryChange};
use nessa_conversation::library_wire::{place_asked, place_told};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ArtifactPlace;

use super::refusals::unchanged;
use super::{artifact, chat, malformed, ArtifactsArea};

fn name<E>(name: String) -> Result<ArtifactName, Refused<E>> {
    ArtifactName::new(name).map_err(|_| malformed())
}

fn place<E>(place: &ArtifactPlace) -> Result<Place, Refused<E>> {
    place_asked(place).ok_or_else(malformed)
}

fn placed(request_id: String, arranged: Arranged) -> ArtifactPlacement {
    ArtifactPlacement {
        request_id,
        artifact_id: arranged.item,
        name: arranged.name.as_str().to_owned(),
        place: place_told(&arranged.place),
        change: arranged.change,
    }
}

#[async_trait]
impl Handle<ArtifactCreate> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactCreateParams,
    ) -> Result<ArtifactPlacement, Refused<ArtifactCreateError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        let made = artifacts
            .create(by, name(params.name)?, place(&params.place)?)
            .await
            .map_err(unchanged)?;
        Ok(ArtifactPlacement {
            request_id: params.request_id,
            artifact_id: made.id.to_string(),
            name: made.name.as_str().to_owned(),
            place: place_told(&made.place),
            change: made.change,
        })
    }
}

#[async_trait]
impl Handle<ArtifactRename> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactRenameParams,
    ) -> Result<ArtifactPlacement, Refused<ArtifactRenameError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::RenameArtifact {
            id: artifact(&params.artifact_id)?,
            expected: name(params.expected_name)?,
            name: name(params.name)?,
        };
        let arranged = artifacts.arrange(by, change).await.map_err(unchanged)?;
        Ok(placed(params.request_id, arranged))
    }
}

#[async_trait]
impl Handle<ArtifactMove> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactMoveParams,
    ) -> Result<ArtifactPlacement, Refused<ArtifactMoveError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        let change = LibraryChange::MoveArtifact {
            id: artifact(&params.artifact_id)?,
            place: place(&params.place)?,
        };
        let arranged = artifacts.arrange(by, change).await.map_err(unchanged)?;
        Ok(placed(params.request_id, arranged))
    }
}

#[async_trait]
impl Handle<ArtifactDelete> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactDeleteParams,
    ) -> Result<LibraryChangeResult, Refused<ArtifactDeleteError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        artifacts
            .delete(by, artifact(&params.artifact_id)?)
            .await
            .map_err(unchanged)?;
        Ok(LibraryChangeResult {
            request_id: params.request_id,
            applied: true,
        })
    }
}

#[async_trait]
impl Handle<ArtifactLink> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactLinkParams,
    ) -> Result<LibraryChangeResult, Refused<ArtifactLinkError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        let applied = artifacts
            .link(
                by,
                artifact(&params.artifact_id)?,
                chat(&params.conversation_id)?,
            )
            .await
            .map_err(unchanged)?;
        Ok(LibraryChangeResult {
            request_id: params.request_id,
            applied,
        })
    }
}

#[async_trait]
impl Handle<ArtifactUnlink> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactLinkParams,
    ) -> Result<LibraryChangeResult, Refused<ArtifactUnlinkError>> {
        let (by, artifacts) = self.acting(caller, &params.request_id).await?;
        let applied = artifacts
            .unlink(
                by,
                artifact(&params.artifact_id)?,
                chat(&params.conversation_id)?,
            )
            .await
            .map_err(unchanged)?;
        Ok(LibraryChangeResult {
            request_id: params.request_id,
            applied,
        })
    }
}

#[async_trait]
impl Handle<ArtifactOpened> for ArtifactsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactOpenedParams,
    ) -> Result<ArtifactOpenedResult, Refused<ArtifactOpenedError>> {
        let (reader, artifacts) = self.acting(caller, caller.frame()).await?;
        let reach = match params.conversation_id.as_deref() {
            Some(id) => ArtifactReach::Chat(chat(id)?, CommentReader::Checked),
            None => ArtifactReach::Artifact,
        };
        let marked = artifacts
            .opened(reader, reach, artifact(&params.artifact_id)?)
            .await
            .map_err(unchanged)?;
        Ok(ArtifactOpenedResult { marked })
    }
}
