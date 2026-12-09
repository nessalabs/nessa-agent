use std::io::{Read, Write};
use std::path::Path;

use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use ring::signature::{Ed25519KeyPair, KeyPair};
use zeroize::Zeroizing;

use crate::nessa_cloud::domain::GatewayPublicKey;

const SEED_LEN: usize = 32;
const KEY_FILENAME: &str = "gateway-key";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityKeyProblem {
    Io,
    Corrupt,
    Crypto,
}

pub struct CloudGatewayIdentity {
    key_pair: Ed25519KeyPair,
    public_key: GatewayPublicKey,
}

impl CloudGatewayIdentity {
    pub fn from_seed(seed: &[u8; SEED_LEN]) -> Result<Self, IdentityKeyProblem> {
        let key_pair =
            Ed25519KeyPair::from_seed_unchecked(seed).map_err(|_| IdentityKeyProblem::Crypto)?;
        let mut pk_bytes = [0u8; 32];
        pk_bytes.copy_from_slice(key_pair.public_key().as_ref());
        Ok(Self {
            key_pair,
            public_key: GatewayPublicKey::from_bytes(pk_bytes),
        })
    }

    pub fn load_or_create(directory: &Path) -> Result<Self, IdentityKeyProblem> {
        create_directory(directory).map_err(|_| IdentityKeyProblem::Io)?;
        let key_path = directory.join(KEY_FILENAME);

        if let Ok(meta) = std::fs::symlink_metadata(&key_path) {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                return Err(IdentityKeyProblem::Corrupt);
            }
            return Self::read_existing(&key_path);
        }

        let mut seed = Zeroizing::new([0u8; SEED_LEN]);
        getrandom::fill(seed.as_mut()).map_err(|_| IdentityKeyProblem::Crypto)?;

        let mut temp = PrivateTempFile::new_in(directory).map_err(|_| IdentityKeyProblem::Io)?;
        temp.as_file_mut()
            .write_all(seed.as_ref())
            .and_then(|()| temp.as_file().sync_all())
            .map_err(|_| IdentityKeyProblem::Io)?;

        match temp.publish(&key_path) {
            Ok(()) => {
                sync_directory(directory).map_err(|_| IdentityKeyProblem::Io)?;
                Self::from_seed(&seed)
            }
            Err(_) => Self::read_existing(&key_path),
        }
    }

    fn read_existing(path: &Path) -> Result<Self, IdentityKeyProblem> {
        let meta = std::fs::symlink_metadata(path).map_err(|_| IdentityKeyProblem::Io)?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(IdentityKeyProblem::Corrupt);
        }
        let mut file = std::fs::File::open(path).map_err(|_| IdentityKeyProblem::Io)?;
        let mut buf = Zeroizing::new(Vec::with_capacity(SEED_LEN + 1));
        std::io::Read::by_ref(&mut file)
            .take((SEED_LEN + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|_| IdentityKeyProblem::Io)?;
        if buf.len() != SEED_LEN {
            return Err(IdentityKeyProblem::Corrupt);
        }
        let mut seed = Zeroizing::new([0u8; SEED_LEN]);
        seed.copy_from_slice(&buf);
        Self::from_seed(&seed)
    }

    pub fn public_key(&self) -> GatewayPublicKey {
        self.public_key
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        let sig = self.key_pair.sign(message);
        let mut out = [0u8; 64];
        out.copy_from_slice(sig.as_ref());
        out
    }
}
