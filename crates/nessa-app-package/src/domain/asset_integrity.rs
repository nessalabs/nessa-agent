use nessa_types::app_identity::ExtensionAppId;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetIntegrityError {
    LengthMismatch,
    DigestMismatch,
}

#[derive(Debug)]
pub struct VerifiedAsset<'a> {
    app_id: &'a ExtensionAppId,
    bytes: &'a [u8],
}

impl<'a> VerifiedAsset<'a> {
    pub fn app_id(&self) -> &'a ExtensionAppId {
        self.app_id
    }

    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

pub fn verify_asset<'a>(
    app_id: &'a ExtensionAppId,
    bytes: &'a [u8],
    expected_byte_count: u64,
    expected_sha256: [u8; 32],
) -> Result<VerifiedAsset<'a>, AssetIntegrityError> {
    check_size(bytes.len(), expected_byte_count)?;
    let actual_sha256: [u8; 32] = Sha256::digest(bytes).into();
    if actual_sha256 != expected_sha256 {
        return Err(AssetIntegrityError::DigestMismatch);
    }

    Ok(VerifiedAsset { app_id, bytes })
}

pub(super) fn check_size(actual: usize, expected: u64) -> Result<(), AssetIntegrityError> {
    if u64::try_from(actual) != Ok(expected) {
        return Err(AssetIntegrityError::LengthMismatch);
    }
    Ok(())
}
