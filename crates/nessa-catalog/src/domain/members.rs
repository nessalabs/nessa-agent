use super::RuntimeRules;
use nessa_model_egress::domain::PriceTable;
use nessa_sdk::application::model_catalog::ModelCatalog;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PriceDigest([u8; 32]);

impl PriceDigest {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    pub fn parse_hex(text: &str) -> Option<Self> {
        if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()) {
            return None;
        }
        let mut bytes = [0u8; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(Self(bytes))
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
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

#[derive(Clone, Debug)]
pub struct CatalogMembers {
    models: Arc<ModelCatalog>,
    added: Arc<BTreeSet<(String, String)>>,
    prices: PriceBook,
    runtimes: Arc<RuntimeRules>,
}

impl CatalogMembers {
    pub fn new(
        models: ModelCatalog,
        added: BTreeSet<(String, String)>,
        prices: PriceBook,
        runtimes: RuntimeRules,
    ) -> Self {
        Self {
            models: Arc::new(models),
            added: Arc::new(added),
            prices,
            runtimes: Arc::new(runtimes),
        }
    }

    pub fn added_by_override(&self, provider: &str, model_id: &str) -> bool {
        self.added
            .contains(&(provider.to_owned(), model_id.to_owned()))
    }

    pub fn models(&self) -> &ModelCatalog {
        &self.models
    }

    pub fn prices(&self) -> &PriceBook {
        &self.prices
    }

    pub fn runtimes(&self) -> &RuntimeRules {
        &self.runtimes
    }

    pub fn same_as(&self, other: &Self) -> bool {
        self.prices.digest == other.prices.digest
            && self.models.models() == other.models.models()
            && self.runtimes.as_ref() == other.runtimes.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideState {
    None,
    Applied { sha256: String },
    Invalid { problem: String },
}

impl OverrideState {
    pub const PROBLEM_BYTES: usize = 512;

    pub fn invalid(problem: impl Into<String>) -> Self {
        let mut problem = problem.into();
        if problem.len() > Self::PROBLEM_BYTES {
            let mut end = Self::PROBLEM_BYTES;
            while !problem.is_char_boundary(end) {
                end -= 1;
            }
            problem.truncate(end);
        }
        if problem.is_empty() {
            problem.push_str("override.json is invalid");
        }
        Self::Invalid { problem }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Applied { .. } => "applied",
            Self::Invalid { .. } => "invalid",
        }
    }

    pub fn problem(&self) -> Option<&str> {
        match self {
            Self::Invalid { problem } => Some(problem),
            _ => None,
        }
    }
}
