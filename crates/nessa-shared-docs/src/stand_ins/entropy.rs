use nessa_cloud_sealing::{Entropy, SealingProblem};
use ring::digest::{digest, SHA256};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct StandInEntropy(AtomicU64);

impl Entropy for StandInEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        for part in bytes.chunks_mut(32) {
            let drawn = self.0.fetch_add(1, Ordering::Relaxed);
            let drawn = digest(&SHA256, &drawn.to_be_bytes());
            part.copy_from_slice(&drawn.as_ref()[..part.len()]);
        }
        Ok(())
    }
}

impl From<u64> for StandInEntropy {
    fn from(start: u64) -> Self {
        Self(AtomicU64::new(start))
    }
}
