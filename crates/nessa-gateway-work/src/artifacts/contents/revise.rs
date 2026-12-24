use async_trait::async_trait;
use nessa_contract_work::methods::{ArtifactsAddVersion, ArtifactsAddVersionError};
use nessa_contract_work::shapes::{ArtifactsAddVersionParams, ArtifactsAddVersionResult};
use nessa_conversation::application::ArtifactRevise as Revision;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::Method;

use super::super::{artifact, chat, malformed};
use super::refusals::{unchanged, Told};
use super::{themselves, ContentsArea};

#[async_trait]
impl Handle<ArtifactsAddVersion> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactsAddVersionParams,
    ) -> Result<ArtifactsAddVersionResult, Refused<ArtifactsAddVersionError>> {
        let contents = self.contents()?;
        let chat = chat(&params.session_id)?;
        let ask = Revision {
            artifact: artifact(&params.artifact_id)?,
            base_version: u32::try_from(params.if_version).map_err(|_| malformed())?,
            digest: params.upload.digest,
            size: params.upload.size,
            replace: params.replace,
        };
        self.door
            .to_change(ArtifactsAddVersion::NAME, caller, &chat)
            .await
            .map_err(Told::closed)?;
        let written = contents
            .revise(themselves(caller, &params.request_id), chat, ask)
            .await
            .map_err(unchanged)?;
        Ok(ArtifactsAddVersionResult {
            request_id: params.request_id,
            artifact_id: written.id.to_string(),
            version: u64::from(written.version),
            revision: written.change,
        })
    }
}
