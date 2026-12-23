use nessa_cloud_contract::{
    DescribeDeviceRequest, Device, DeviceList, DeviceReach, EndSignInRequest, SignInEnded,
};
use nessa_cloud_sealing::to_text;

use super::{client::read_answer, signed_in::cannot_be_sent, SignedInClient};
use crate::domain::{
    Applied, CallError, CallProblem, CloudRequest, Method, ReachClaim, RequestId, Target,
};

impl SignedInClient {
    pub async fn devices(&self) -> Result<DeviceList, CallError> {
        self.read(target(&["devices"])?).await
    }

    pub async fn describe_device(
        &self,
        request_id: RequestId,
        revision: u64,
        name: &str,
        reach: Option<DeviceReach>,
    ) -> Result<Device, CallError> {
        let description = DescribeDeviceRequest {
            request_id: request_id.into(),
            revision,
            name: name.to_owned(),
            reach,
        };
        self.change(Method::Put, target(&["devices", "me"])?, &description)
            .await
    }

    pub async fn signed_reach(&self, claim: ReachClaim<'_>) -> Result<DeviceReach, CallError> {
        let token = self.sign_in().token();
        let statement = claim.statement(token.account(), token.device());
        let signature = self
            .sign_in()
            .key()
            .sign(&statement)
            .await
            .map_err(|_| CallError::new(CallProblem::KeyUnavailable, Applied::No))?;
        Ok(DeviceReach {
            relay: claim.relay.to_owned(),
            native_key: to_text(claim.native_key),
            sequence: claim.sequence,
            signature: to_text(&signature),
        })
    }

    pub async fn end_sign_in(
        &self,
        sign_in: &str,
        for_good: bool,
    ) -> Result<SignInEnded, CallError> {
        let request = end_request(sign_in, for_good)?;
        read_answer(&self.send(&request).await?)
    }

    pub async fn sign_out(&self, for_good: bool) -> Result<(), CallError> {
        let own = self.sign_in().token();
        let request = end_request(own.sign_in(), for_good)?;
        match self.send_without_renewing(&request).await {
            Ok(_) => Ok(()),
            Err(error) if *error.problem() == CallProblem::SignInRequired => Ok(()),
            Err(error) => Err(error),
        }
    }
}

fn target(path: &[&str]) -> Result<Target, CallError> {
    Target::of(path).map_err(cannot_be_sent)
}

fn end_request(sign_in: &str, for_good: bool) -> Result<CloudRequest, CallError> {
    CloudRequest::post(
        target(&["devices", "sign-ins", sign_in, "end"])?,
        &EndSignInRequest { for_good },
    )
    .map_err(cannot_be_sent)
}
