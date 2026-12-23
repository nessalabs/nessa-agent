use crate::{Entropy, SealingProblem};

pub const DEVICE_PREFIX: &str = "device_";

pub fn random_id(entropy: &dyn Entropy, prefix: &str) -> Result<String, SealingProblem> {
    let mut bytes = [0; 16];
    entropy.fill(&mut bytes)?;
    Ok(format!("{prefix}{:032x}", u128::from_be_bytes(bytes)))
}
