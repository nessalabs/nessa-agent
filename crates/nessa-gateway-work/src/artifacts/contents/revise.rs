use async_trait::async_trait;
use nessa_conversation::application::ArtifactRevise as Revision;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::Method;
use nessa_protocol::product::generated::{ArtifactReviseParams, ArtifactWriteResult};
use nessa_protocol::product::methods::{ArtifactRevise, ArtifactReviseError};

use super::super::{artifact, chat, malformed};
use super::refusals::{unchanged, Told};
use super::{themselves, ContentsArea};

#[async_trait]
impl Handle<ArtifactRevise> for ContentsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ArtifactReviseParams,
    ) -> Result<ArtifactWriteResult, Refused<ArtifactReviseError>> {
        let contents = self.contents()?;
        let chat = chat(&params.conversation_id)?;
        let ask = Revision {
            artifact: artifact(&params.artifact_id)?,
            base_version: u32::try_from(params.base_version).map_err(|_| malformed())?,
            digest: params.upload.digest,
            size: params.upload.size,
            replace: params.replace,
        };
        self.door
            .to_change(ArtifactRevise::NAME, caller, &chat)
            .await
            .map_err(Told::closed)?;
        let written = contents
            .revise(themselves(caller, &params.request_id), chat, ask)
            .await
            .map_err(unchanged)?;
        Ok(ArtifactWriteResult {
            request_id: params.request_id,
            artifact_id: written.id.to_string(),
            version: u64::from(written.version),
            change: written.change,
        })
    }
}
