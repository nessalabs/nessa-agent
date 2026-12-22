use nessa_cloud_sealing::{Entropy, SealingProblem};

pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        getrandom::fill(bytes).map_err(|_| SealingProblem::NoRandomness)
    }
}
