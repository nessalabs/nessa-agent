use super::Faults;
use crate::application::SignIns;
use crate::application::SignedIn;
use crate::domain::SignInProblem;
use async_trait::async_trait;
use nessa_cloud_sealing::{Entropy, SealingProblem};
use nessa_timer::WallClock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

#[derive(Default)]
pub struct ManualClock(AtomicU64);

impl ManualClock {
    pub fn at(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }

    pub fn step_back(&self, ms: u64) {
        self.0.fetch_sub(ms, Ordering::SeqCst);
    }

    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl WallClock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
pub struct SeededEntropy(AtomicU64);

impl SeededEntropy {
    pub fn seeded(seed: u32) -> Self {
        Self(AtomicU64::new(u64::from(seed) << 32))
    }
}

impl Entropy for SeededEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        for chunk in bytes.chunks_mut(32) {
            let next = self.0.fetch_add(1, Ordering::SeqCst);
            let digest = ring::digest::digest(&ring::digest::SHA256, &next.to_be_bytes());
            chunk.copy_from_slice(&digest.as_ref()[..chunk.len()]);
        }
        Ok(())
    }
}

pub struct StandInSignIns {
    pub faults: Faults,
    answer: Mutex<Result<Option<SignedIn>, SignInProblem>>,
}

impl StandInSignIns {
    pub fn new(signed_in: Option<SignedIn>) -> Self {
        Self {
            faults: Faults::default(),
            answer: Mutex::new(Ok(signed_in)),
        }
    }

    pub fn set(&self, answer: Result<Option<SignedIn>, SignInProblem>) {
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner) = answer;
    }
}

#[async_trait]
impl SignIns for StandInSignIns {
    async fn current(&self) -> Result<Option<SignedIn>, SignInProblem> {
        if self.faults.next().await.is_some() {
            return Err(SignInProblem::StorageUnavailable);
        }
        self.answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
