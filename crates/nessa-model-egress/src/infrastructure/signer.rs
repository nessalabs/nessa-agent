use std::io::Write;
use std::path::{Path, PathBuf};

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};

use crate::application::{MintError, SignatureCheck, TokenSigner};

pub struct Ed25519Signer(Ed25519KeyPair);

impl TokenSigner for Ed25519Signer {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, MintError> {
        Ok(self.0.sign(message).as_ref().to_vec())
    }
}

impl Ed25519Signer {
    pub fn generate() -> Result<(Self, Vec<u8>), MintError> {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| MintError::SignerUnavailable("no random bytes".into()))?;
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref())
            .map_err(|_| MintError::SignerUnavailable("a fresh key did not parse".into()))?;
        Ok((Self(pair), document.as_ref().to_vec()))
    }

    pub fn public_key(&self) -> Vec<u8> {
        self.0.public_key().as_ref().to_vec()
    }
}

pub struct Ed25519Check(Vec<u8>);

impl Ed25519Check {
    pub fn new(public_key: Vec<u8>) -> Self {
        Self(public_key)
    }
}

impl SignatureCheck for Ed25519Check {
    fn verify(&self, message: &[u8], signature: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, &self.0)
            .verify(message, signature)
            .is_ok()
    }
}

pub struct SignerFiles {
    private: PathBuf,
    public: PathBuf,
}

impl SignerFiles {
    pub fn in_directory(directory: &Path) -> Self {
        Self {
            private: directory.join("turn-signer.pk8"),
            public: directory.join("turn-signer.pub"),
        }
    }

    pub fn signer(&self) -> std::io::Result<Ed25519Signer> {
        if let Ok(document) = std::fs::read(&self.private) {
            return Ed25519KeyPair::from_pkcs8(&document)
                .map(Ed25519Signer)
                .map_err(|_| std::io::Error::other("the turn signer key is damaged"));
        }
        let (signer, document) =
            Ed25519Signer::generate().map_err(|error| std::io::Error::other(error.to_string()))?;
        if let Some(parent) = self.private.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_private(&self.private, &document)?;
        write_private(&self.public, hex(&signer.public_key()).as_bytes())?;
        Ok(signer)
    }

    pub fn check(&self) -> std::io::Result<Ed25519Check> {
        let text = std::fs::read_to_string(&self.public)?;
        let key = unhex(text.trim())
            .ok_or_else(|| std::io::Error::other("the turn signer public key is damaged"))?;
        Ok(Ed25519Check(key))
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let staged = path.with_extension("staged");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&staged)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&staged, path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}
