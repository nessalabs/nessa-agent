use nessa_cloud_sealing::{Entropy, SealingProblem};

pub struct SystemRandomness;

impl Entropy for SystemRandomness {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        getrandom::fill(bytes).map_err(|_| SealingProblem::NoRandomness)
    }
}
