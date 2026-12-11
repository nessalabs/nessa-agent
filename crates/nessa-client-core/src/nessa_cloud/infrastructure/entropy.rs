use crate::nessa_cloud::application::CloudEntropy;
use crate::nessa_cloud::domain::CloudFailure;
use nessa_auth::adapters::pairing::{OsEntropy, RngCore};

/// The operating system's randomness.
pub struct OsCloudEntropy;

impl CloudEntropy for OsCloudEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), CloudFailure> {
        OsEntropy
            .try_fill_bytes(bytes)
            .map_err(|_| CloudFailure::Unavailable)
    }
}
