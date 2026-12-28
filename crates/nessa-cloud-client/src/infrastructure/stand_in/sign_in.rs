use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::sync::watch;

use crate::{
    application::{CallMemory, DeviceKey, KeyUnavailable, NotKept, SignIn},
    domain::DeviceToken,
    SeedKey,
};

struct Held {
    token: Mutex<DeviceToken>,
    key: SwitchableKey,
    memory: CallMemory,
    counts: watch::Sender<bool>,
    refusals: Mutex<u32>,
    keeps: Mutex<bool>,
}

struct SwitchableKey {
    key: SeedKey,
    is_there: Mutex<bool>,
}

#[async_trait]
impl DeviceKey for SwitchableKey {
    async fn sign(&self, statement: &[u8]) -> Result<[u8; 64], KeyUnavailable> {
        if !*self.is_there.lock().expect("a test holds no lock") {
            return Err(KeyUnavailable);
        }
        self.key.sign(statement).await
    }
}

#[derive(Clone)]
pub struct StandInSignIn(Arc<Held>);

impl StandInSignIn {
    pub fn new(token: DeviceToken, key: SeedKey) -> Self {
        Self(Arc::new(Held {
            token: Mutex::new(token),
            key: SwitchableKey {
                key,
                is_there: Mutex::new(true),
            },
            memory: CallMemory::default(),
            counts: watch::Sender::new(true),
            refusals: Mutex::new(0),
            keeps: Mutex::new(true),
        }))
    }

    pub fn end(&self) {
        self.0.counts.send_replace(false);
    }

    pub fn hand_over_to(&self, token: DeviceToken) {
        *self.0.token.lock().expect("a test holds no lock") = token;
    }

    pub fn lose_the_key(&self) {
        *self.0.key.is_there.lock().expect("a test holds no lock") = false;
    }

    pub fn stop_keeping(&self) {
        *self.0.keeps.lock().expect("a test holds no lock") = false;
    }

    pub fn refusals(&self) -> u32 {
        *self.0.refusals.lock().expect("a test holds no lock")
    }
}

#[async_trait]
impl SignIn for StandInSignIn {
    fn token(&self) -> DeviceToken {
        self.0.token.lock().expect("a test holds no lock").clone()
    }

    fn key(&self) -> &dyn DeviceKey {
        &self.0.key
    }

    fn memory(&self) -> &CallMemory {
        &self.0.memory
    }

    fn still_counts(&self) -> bool {
        *self.0.counts.borrow()
    }

    async fn ended(&self) {
        let mut counts = self.0.counts.subscribe();
        let _ = counts.wait_for(|counts| !counts).await;
    }

    fn refused(&self) {
        *self.0.refusals.lock().expect("a test holds no lock") += 1;
    }

    async fn keep(&self, renewed: &DeviceToken) -> Result<(), NotKept> {
        if !*self.0.keeps.lock().expect("a test holds no lock") {
            return Err(NotKept);
        }
        self.hand_over_to(renewed.clone());
        Ok(())
    }
}
