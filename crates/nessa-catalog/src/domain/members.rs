pub use nessa_catalog_core::members::OverrideState;
use nessa_catalog_core::members::{format_sha256_hex, parse_sha256_hex};
use nessa_model_egress::domain::PriceTable;
use sha2::{Digest, Sha256};
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PriceDigest([u8; 32]);

impl PriceDigest {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    pub fn parse_hex(text: &str) -> Option<Self> {
        parse_sha256_hex(text).map(Self)
    }

    pub fn hex(&self) -> String {
        format_sha256_hex(&self.0)
    }
}

impl fmt::Debug for PriceDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.hex())
    }
}

impl fmt::Display for PriceDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.hex())
    }
}

#[derive(Clone, Debug)]
pub struct PriceBook {
    bytes: Arc<[u8]>,
    table: Arc<PriceTable>,
    digest: PriceDigest,
}

impl PriceBook {
    pub fn new(bytes: Vec<u8>, table: PriceTable) -> Self {
        let digest = PriceDigest::of(&bytes);
        Self {
            bytes: bytes.into(),
            table: Arc::new(table),
            digest,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn table(&self) -> &Arc<PriceTable> {
        &self.table
    }

    pub fn digest(&self) -> PriceDigest {
        self.digest
    }
}

pub fn override_sha256(bytes: &[u8]) -> String {
    format_sha256_hex(&Sha256::digest(bytes).into())
}
