use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::BrowserLoginCodeResult;
use nessa_protocol::product::methods::{BrowserLoginCode, BrowserLoginCodeError};
use uuid::Uuid;

use super::{CredentialsArea, NotMinted};

#[async_trait]
impl Handle<BrowserLoginCode> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<BrowserLoginCodeResult, Refused<BrowserLoginCodeError>> {
        let credential_id = format!("browser-{}", Uuid::new_v4());
        let now = self.clock.unix_seconds();
        let minted = self
            .login_codes
            .mint(&credential_id, caller.credential(), now);
        let minted = minted.map_err(|refusal| match refusal {
            NotMinted::TooMany => Refused::Because(BrowserLoginCodeError::BrowserLoginCodesFull),
            NotMinted::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        })?;
        Ok(BrowserLoginCodeResult {
            code: minted.code,
            credential_id,
            expires_at: minted.expires_at,
        })
    }
}
