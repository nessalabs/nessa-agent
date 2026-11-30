use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fmt;

/// The hash a repository names its objects with (`extensions.objectFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectFormat {
    Sha1,
    Sha256,
}

impl ObjectFormat {
    pub const fn hex_len(self) -> usize {
        match self {
            Self::Sha1 => 40,
            Self::Sha256 => 64,
        }
    }
}

/// A git object id: lowercase hex, 40 characters (SHA-1) or 64 (SHA-256).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(String);

impl ObjectId {
    pub fn parse(text: &str) -> Option<Self> {
        let sized = text.len() == ObjectFormat::Sha1.hex_len()
            || text.len() == ObjectFormat::Sha256.hex_len();
        let hex = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (sized && hex).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Git's id for "no object": all zeros.
    pub fn is_null(&self) -> bool {
        self.0.bytes().all(|byte| byte == b'0')
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id git gives a blob of `bytes`: the hash of `"blob <len>\0"` then the
/// bytes, in the repository's object format.
pub fn blob_id(format: ObjectFormat, bytes: &[u8]) -> ObjectId {
    let header = format!("blob {}\0", bytes.len());
    let hex = match format {
        ObjectFormat::Sha1 => hex(Sha1::new()
            .chain_update(header)
            .chain_update(bytes)
            .finalize()),
        ObjectFormat::Sha256 => hex(Sha256::new()
            .chain_update(header)
            .chain_update(bytes)
            .finalize()),
    };
    ObjectId(hex)
}

/// [`blob_id`] over bytes that arrive in pieces, for a file too large to
/// hold. `len` is the length the pieces add up to.
pub struct BlobHasher {
    state: Hasher,
    expected: u64,
    seen: u64,
}

enum Hasher {
    Sha1(Sha1),
    Sha256(Sha256),
}

impl BlobHasher {
    pub fn new(format: ObjectFormat, len: u64) -> Self {
        let header = format!("blob {len}\0");
        let state = match format {
            ObjectFormat::Sha1 => Hasher::Sha1(Sha1::new().chain_update(&header)),
            ObjectFormat::Sha256 => Hasher::Sha256(Sha256::new().chain_update(&header)),
        };
        Self {
            state,
            expected: len,
            seen: 0,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.seen += bytes.len() as u64;
        match &mut self.state {
            Hasher::Sha1(hash) => hash.update(bytes),
            Hasher::Sha256(hash) => hash.update(bytes),
        }
    }

    /// The id, or `None` when the pieces did not add up to the length given.
    pub fn finish(self) -> Option<ObjectId> {
        if self.seen != self.expected {
            return None;
        }
        Some(ObjectId(match self.state {
            Hasher::Sha1(hash) => hex(hash.finalize()),
            Hasher::Sha256(hash) => hex(hash.finalize()),
        }))
    }
}

pub(super) fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
