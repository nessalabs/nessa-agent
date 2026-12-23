use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::application::{ConversationCaller, ConversationService};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::{AppsTrustedResult, AppsUntrustParams, AppsUntrustResult};
use nessa_protocol::product::methods::{
    AppsTrusted, AppsTrustedError, AppsUntrust, AppsUntrustError,
};

use super::{asked, malformed, LONGEST_REQUEST};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MayBeTrusted;

#[async_trait]
pub trait TrustedApps: Send + Sync {
    fn trusted(&self) -> Vec<String>;

    async fn untrust(&self, by: ConversationCaller, server: &str) -> Result<bool, MayBeTrusted>;
}

pub struct ServiceTrustedApps(pub Arc<ConversationService>);

#[async_trait]
impl TrustedApps for ServiceTrustedApps {
    fn trusted(&self) -> Vec<String> {
        self.0.trusted_apps().unwrap_or_default()
    }

    async fn untrust(&self, by: ConversationCaller, server: &str) -> Result<bool, MayBeTrusted> {
        self.0
            .untrust_app(&by, server)
            .await
            .map_err(|_| MayBeTrusted)
    }
}

pub struct TrustedAppsArea {
    pub trusted: Option<Arc<dyn TrustedApps>>,
}

impl TrustedAppsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AppsTrusted, _>(&area)
            .on::<AppsUntrust, _>(&area)
    }

    fn trusted<E>(&self) -> Result<&dyn TrustedApps, Refused<E>> {
        self.trusted
            .as_deref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))
    }
}

#[async_trait]
impl Handle<AppsTrusted> for TrustedAppsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<AppsTrustedResult, Refused<AppsTrustedError>> {
        let servers = self.trusted()?.trusted();
        Ok(AppsTrustedResult { servers })
    }
}

#[async_trait]
impl Handle<AppsUntrust> for TrustedAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsUntrustParams,
    ) -> Result<AppsUntrustResult, Refused<AppsUntrustError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        if params.server.is_empty() {
            return Err(malformed());
        }
        let by = ConversationCaller::signed_in(caller.session(), params.request_id.clone());
        let applied = self
            .trusted()?
            .untrust(by, &params.server)
            .await
            .map_err(|MayBeTrusted| Refused::UnknownShared(SharedRefusal::Unavailable))?;
        Ok(AppsUntrustResult {
            request_id: params.request_id,
            applied,
        })
    }
}
