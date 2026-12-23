use async_trait::async_trait;
use nessa_contract_sessions::methods::{ReplyStyleRead, ReplyStyleSet};
use nessa_contract_sessions::shapes::{
    ReplyStyleReadParams, ReplyStyleRole, ReplyStyleSelection, ReplyStyleSetParams, ReplyStyles,
};
use nessa_conversation::domain::{ChannelId, ReplyStyle, StyleRole};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;

use super::answers::answer;
use super::{ReplyStyleArea, StylesFailed};
use crate::door::themselves;

fn channel_not_found() -> Refused<UnlistedCode> {
    Refused::Because(UnlistedCode(
        ConversationErrorCode::ChannelNotFound.as_str(),
    ))
}

const UNAVAILABLE: UnlistedCode = UnlistedCode("reply_style_unavailable");
const INVALID: Refused<UnlistedCode> = Refused::Shared(SharedRefusal::InvalidRequest);

fn channel(id: Option<String>) -> Result<Option<ChannelId>, Refused<UnlistedCode>> {
    id.map(|id| ChannelId::new(&id).map_err(|_| INVALID))
        .transpose()
}

fn chosen(
    mode: ReplyStyleSelection,
    text: Option<String>,
) -> Result<Option<ReplyStyle>, Refused<UnlistedCode>> {
    match (mode, text) {
        (ReplyStyleSelection::Default, None) => Ok(None),
        (ReplyStyleSelection::Plain, None) => Ok(Some(ReplyStyle::Plain)),
        (ReplyStyleSelection::Off, None) => Ok(Some(ReplyStyle::Off)),
        (ReplyStyleSelection::Custom, Some(text)) => {
            ReplyStyle::custom(&text).map(Some).ok_or(INVALID)
        }
        _ => Err(INVALID),
    }
}

fn role(role: ReplyStyleRole) -> StyleRole {
    match role {
        ReplyStyleRole::Coordinator => StyleRole::Coordinator,
        ReplyStyleRole::Thread => StyleRole::Thread,
    }
}

#[async_trait]
impl Handle<ReplyStyleRead> for ReplyStyleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ReplyStyleReadParams,
    ) -> Result<ReplyStyles, Refused<UnlistedCode>> {
        let by = themselves(caller, caller.frame().to_owned());
        match self.styles.read(by, channel(params.channel_id)?).await {
            Ok(settings) => Ok(answer(&settings)),
            Err(StylesFailed::ChannelNotFound) => Err(channel_not_found()),
            Err(StylesFailed::NotConfigured | StylesFailed::Unavailable) => {
                Err(Refused::Because(UNAVAILABLE))
            }
        }
    }
}

#[async_trait]
impl Handle<ReplyStyleSet> for ReplyStyleArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ReplyStyleSetParams,
    ) -> Result<ReplyStyles, Refused<UnlistedCode>> {
        let by = themselves(caller, caller.frame().to_owned());
        let channel = channel(params.channel_id)?;
        let choice = chosen(params.mode, params.text)?;
        let kept = self.styles.choose(by, channel, role(params.role), choice);
        match kept.await {
            Ok(settings) => Ok(answer(&settings)),
            Err(StylesFailed::ChannelNotFound) => Err(channel_not_found()),
            Err(StylesFailed::NotConfigured) => Err(Refused::Because(UNAVAILABLE)),
            Err(StylesFailed::Unavailable) => Err(Refused::Unknown(UNAVAILABLE)),
        }
    }
}
