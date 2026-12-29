use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_client::{
    Applied, CallError, CallMemory, CallProblem, CloudClient, CloudRequest, DeviceKey, DeviceToken,
    Method, NotKept, RequestProblem, SeedKey, SignIn, SignedCalls, SignedInClient, Target,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::application::{Holding, Pass};

#[derive(Clone)]
pub struct CloudCalls {
    cloud: CloudClient,
}

impl CloudCalls {
    #[must_use]
    pub fn new(cloud: CloudClient) -> Self {
        Self { cloud }
    }

    #[must_use]
    pub fn of(&self, holding: &Arc<Holding>) -> SignedInClient {
        self.client(holding.pass().clone())
    }

    #[must_use]
    pub fn with(&self, pass: Pass) -> CallsWithPass {
        CallsWithPass {
            client: self.client(pass.clone()),
            pass,
        }
    }

    fn client(&self, pass: Pass) -> SignedInClient {
        self.cloud.signed_in(OneSignIn {
            key: SeedKey::new(pass.keys().signing.clone()),
            pass,
        })
    }
}

#[derive(Clone)]
pub struct CallsWithPass {
    pass: Pass,
    client: SignedInClient,
}

impl CallsWithPass {
    #[must_use]
    pub fn pass(&self) -> &Pass {
        &self.pass
    }

    pub async fn read<Found: DeserializeOwned>(
        &self,
        target: Result<Target, RequestProblem>,
    ) -> Result<Found, CallError> {
        let _holding = self.holds()?;
        self.client.read(target.map_err(cannot_be_sent)?).await
    }

    pub async fn change<Body, Found>(
        &self,
        method: Method,
        target: Result<Target, RequestProblem>,
        body: &Body,
    ) -> Result<Found, CallError>
    where
        Body: Serialize + Sync + ?Sized,
        Found: DeserializeOwned,
    {
        let _holding = self.holds()?;
        let target = target.map_err(cannot_be_sent)?;
        self.client.change(method, target, body).await
    }

    fn holds(&self) -> Result<Arc<Holding>, CallError> {
        self.pass
            .holds()
            .map_err(|_| CallError::new(CallProblem::SignInEnded, Applied::No))
    }
}

#[async_trait]
impl SignedCalls for CallsWithPass {
    async fn send(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError> {
        let _holding = self.holds()?;
        self.client.send(request).await
    }
}

fn cannot_be_sent(_: RequestProblem) -> CallError {
    CallError::new(CallProblem::CannotBeSent, Applied::No)
}

struct OneSignIn {
    pass: Pass,
    key: SeedKey,
}

#[async_trait]
impl SignIn for OneSignIn {
    fn token(&self) -> DeviceToken {
        self.pass.token()
    }

    fn key(&self) -> &dyn DeviceKey {
        &self.key
    }

    fn memory(&self) -> &CallMemory {
        self.pass.calls()
    }

    fn still_counts(&self) -> bool {
        self.pass.lasts().is_ok()
    }

    async fn ended(&self) {
        self.pass.is_over().await;
    }

    fn refused(&self) {
        self.pass.is_refused();
    }

    async fn keep(&self, renewed: &DeviceToken) -> Result<(), NotKept> {
        self.pass.keeps(renewed).await.map_err(|_| NotKept)
    }
}
