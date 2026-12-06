mod seal;
mod signer;
mod store;
mod wrap;

#[cfg(feature = "contract-tests")]
pub mod contract_tests;

pub use seal::{SealedRow, SEAL_VERSION};
pub use signer::{
    signer_key, DeploymentSigner, SignerError, SignerPublic, DEPLOYMENT_SIGNER_SUBJECT,
};
pub use store::{SealedReads, SealedRows, SecretError, SecretReader, SecretStore};
pub use wrap::{DataKey, KeyWrap, KeyWraps, WrapContext, WrapError, DATA_KEY_BYTES};

pub(crate) use seal::{bound, decrypt, encrypt};
pub(crate) use wrap::admit;
