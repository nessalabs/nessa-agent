//! Shared cryptographic entropy seam at the process boundary.

use std::fmt;

/// The process entropy source could not supply random bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntropyError;

impl fmt::Display for EntropyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("operating system entropy source unavailable")
    }
}

impl std::error::Error for EntropyError {}

/// Cryptographically secure randomness at the process boundary.
pub trait Entropy: Send + Sync {
    /// Fills `bytes` with random bytes from this entropy source.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), EntropyError>;

    /// Allocates and fills `len` random bytes.
    fn bytes(&self, len: usize) -> Result<Vec<u8>, EntropyError> {
        let mut out = vec![0u8; len];
        self.fill(&mut out)?;
        Ok(out)
    }
}

/// Operating-system entropy backed by `getrandom`.
#[derive(Clone, Copy, Debug, Default)]
pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), EntropyError> {
        getrandom::fill(bytes).map_err(|_| EntropyError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_entropy_fills_and_allocates_bytes() {
        let mut buf = [0u8; 32];
        OsEntropy.fill(&mut buf).expect("os entropy fill");
        let allocated = OsEntropy.bytes(32).expect("os entropy bytes");
        assert_eq!(allocated.len(), 32);
    }
}
