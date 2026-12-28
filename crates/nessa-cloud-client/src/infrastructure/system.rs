use std::{sync::Arc, time::UNIX_EPOCH};

use async_trait::async_trait;
use nessa_cloud_sealing::{sign_as_device, Entropy, SealingProblem, SigningSecret};
use nessa_timer::{clock::wall_now, Moment, Sleep, Timer, TokioTimer};

use crate::{
    application::{Clock, CloudClient, CloudClientBuilder, DeviceKey, KeyUnavailable, Transport},
    domain::ServiceAddress,
};

impl CloudClient {
    pub fn builder(
        address: ServiceAddress,
        transport: impl Transport + 'static,
    ) -> CloudClientBuilder {
        CloudClientBuilder::new(
            address,
            Arc::new(transport),
            Arc::new(SystemClock::default()),
            Arc::new(SystemEntropy),
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock(TokioTimer);

impl Timer for SystemClock {
    fn now(&self) -> Moment {
        self.0.now()
    }

    fn sleep_until(&self, deadline: Moment) -> Sleep {
        self.0.sleep_until(deadline)
    }
}

impl Clock for SystemClock {
    fn wall_ms(&self) -> u64 {
        wall_now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok())
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemEntropy;

impl Entropy for SystemEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        getrandom::fill(bytes).map_err(|_| SealingProblem::NoRandomness)
    }
}

#[derive(Clone, Debug)]
pub struct SeedKey(SigningSecret);

impl SeedKey {
    pub fn new(seed: SigningSecret) -> Self {
        Self(seed)
    }
}

#[async_trait]
impl DeviceKey for SeedKey {
    async fn sign(&self, statement: &[u8]) -> Result<[u8; 64], KeyUnavailable> {
        Ok(sign_as_device(&self.0, statement))
    }
}
