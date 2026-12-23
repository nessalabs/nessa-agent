use nessa_vault::application::VaultSecret;
use zeroize::Zeroizing;

use crate::github::application::{GithubSecret, StoreUnavailable};

impl GithubSecret for VaultSecret {
    fn read(&self, generation: u64) -> Result<Option<Zeroizing<Vec<u8>>>, StoreUnavailable> {
        self.read_in(generation).map_err(|_| StoreUnavailable)
    }
    fn write(&self, generation: u64, bytes: &[u8]) -> Result<(), StoreUnavailable> {
        self.write_in(generation, bytes)
            .map_err(|_| StoreUnavailable)
    }
    fn delete(&self, generation: u64) -> Result<(), StoreUnavailable> {
        self.delete_in(generation).map_err(|_| StoreUnavailable)
    }
}
