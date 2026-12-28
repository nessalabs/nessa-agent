use async_trait::async_trait;
use nessa_contract_people::methods::CredentialsCreateLoginCode;
use nessa_contract_people::methods::CredentialsCreateLoginCodeError;
use nessa_contract_people::shapes::CredentialsCreateLoginCodeResult;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use uuid::Uuid;

use super::{CredentialsArea, NotMinted};

#[async_trait]
impl Handle<CredentialsCreateLoginCode> for CredentialsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<CredentialsCreateLoginCodeResult, Refused<CredentialsCreateLoginCodeError>> {
        let credential_id = format!("browser-{}", Uuid::new_v4());
        let now = self.clock.unix_seconds();
        let minted = self
            .login_codes
            .mint(&credential_id, caller.credential(), now);
        let minted = minted.map_err(|refusal| match refusal {
            NotMinted::TooMany => {
                Refused::Because(CredentialsCreateLoginCodeError::BrowserLoginCodesFull)
            }
            NotMinted::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        })?;
        Ok(CredentialsCreateLoginCodeResult {
            code: minted.code,
            credential_id,
            expires_at_seconds: minted.expires_at,
        })
    }
}
