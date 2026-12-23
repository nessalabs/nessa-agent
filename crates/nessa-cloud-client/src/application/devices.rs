use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{
    DescribeDeviceRequest, Device, DeviceList, DeviceReach, EndSignInRequest, SignInEnded,
};
use nessa_cloud_sealing::to_text;

use super::{
    client::read_answer,
    signed_in::cannot_be_sent,
    CallMemory, CloudClient, DeviceKey, NotKept, SignIn, SignedInClient,
};
use crate::domain::{
    Applied, CallError, CallProblem, CloudRequest, DeviceToken, Method, ReachClaim, RequestId,
    Target,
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
        let token = self.token();
        let statement = claim.statement(token.account(), token.device());
        let signature = self
            .cloud()
            .sign(self.caller(&token), &statement)
            .await
            .map_err(|problem| CallError::new(problem, Applied::No))?;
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
}

struct SigningOut {
    token: DeviceToken,
    key: Arc<dyn DeviceKey>,
    memory: CallMemory,
}

#[async_trait]
impl SignIn for SigningOut {
    fn token(&self) -> DeviceToken {
        self.token.clone()
    }

    fn key(&self) -> &dyn DeviceKey {
        self.key.as_ref()
    }

    fn memory(&self) -> &CallMemory {
        &self.memory
    }

    fn still_counts(&self) -> bool {
        true
    }

    async fn ended(&self) {
        std::future::pending().await
    }

    fn refused(&self) {}

    async fn keep(&self, _: &DeviceToken) -> Result<(), NotKept> {
        Err(NotKept)
    }
}

impl CloudClient {
    pub fn signing_out(&self, token: DeviceToken, key: Arc<dyn DeviceKey>) -> SignedInClient {
        self.signed_in(SigningOut {
            token,
            key,
            memory: CallMemory::default(),
        })
    }

    pub async fn sign_out(
        &self,
        token: DeviceToken,
        key: Arc<dyn DeviceKey>,
    ) -> Result<(), CallError> {
        let sign_in = token.sign_in().to_owned();
        let request = end_request(&sign_in, false)?;
        match self.signing_out(token, key).send(&request).await {
            Ok(body) if read_answer::<SignInEnded>(&body)?.sign_in == sign_in => Ok(()),
            Ok(_) => Err(CallError::new(
                CallProblem::AnswerNotUnderstood,
                Applied::Unknown,
            )),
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
