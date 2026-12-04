//! Compact JWS verification for identity tokens: RS256 and ES256 only. The
//! algorithm comes from the key the issuer published, never from the token
//! alone, so `none`, HMAC and a swapped algorithm are refused.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde::Deserialize;
use serde_json::{Map, Value};

/// One public key from the issuer's JWKS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicKey {
    Rsa {
        n: Vec<u8>,
        e: Vec<u8>,
    },
    /// Uncompressed P-256 point, 0x04 || x || y.
    P256(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jwk {
    pub kid: Option<String>,
    pub key: PublicKey,
}

#[derive(Deserialize)]
struct RawJwk {
    kty: String,
    #[serde(default)]
    kid: Option<String>,
    #[serde(default, rename = "use")]
    usage: Option<String>,
    #[serde(default)]
    alg: Option<String>,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    e: Option<String>,
    #[serde(default)]
    crv: Option<String>,
    #[serde(default)]
    x: Option<String>,
    #[serde(default)]
    y: Option<String>,
}

#[derive(Deserialize)]
struct RawJwks {
    keys: Vec<RawJwk>,
}

/// Parse a JWKS document. Keys for encryption, or of a type or curve this
/// verifier does not support, are skipped rather than failing the set.
pub fn parse_jwks(bytes: &[u8]) -> Option<Vec<Jwk>> {
    let raw: RawJwks = serde_json::from_slice(bytes).ok()?;
    let decode = |value: &Option<String>| {
        value
            .as_deref()
            .and_then(|v| URL_SAFE_NO_PAD.decode(v).ok())
    };
    Some(
        raw.keys
            .into_iter()
            .filter(|key| key.usage.as_deref().is_none_or(|usage| usage == "sig"))
            .filter_map(|key| {
                let public = match (key.kty.as_str(), key.alg.as_deref()) {
                    ("RSA", None | Some("RS256")) => PublicKey::Rsa {
                        n: decode(&key.n)?,
                        e: decode(&key.e)?,
                    },
                    ("EC", None | Some("ES256")) if key.crv.as_deref() == Some("P-256") => {
                        let (x, y) = (decode(&key.x)?, decode(&key.y)?);
                        if x.len() != 32 || y.len() != 32 {
                            return None;
                        }
                        let mut point = vec![4];
                        point.extend(x);
                        point.extend(y);
                        PublicKey::P256(point)
                    }
                    _ => return None,
                };
                Some(Jwk {
                    kid: key.kid,
                    key: public,
                })
            })
            .collect(),
    )
}

/// The parts of a token before its signature is checked. Nothing in here is
/// trusted yet.
pub struct Unverified<'a> {
    pub alg: String,
    pub kid: Option<String>,
    signing_input: &'a [u8],
    signature: Vec<u8>,
    payload: Vec<u8>,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    #[serde(default)]
    kid: Option<String>,
    #[serde(default)]
    crit: Option<Value>,
}

pub fn split(token: &[u8]) -> Option<Unverified<'_>> {
    let mut dots = token
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == b'.')
        .map(|(i, _)| i);
    let first = dots.next()?;
    let second = dots.next()?;
    if dots.next().is_some() {
        return None;
    }
    let header: Header =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&token[..first]).ok()?).ok()?;
    // A critical extension this verifier does not understand must refuse.
    if header.crit.is_some() {
        return None;
    }
    Some(Unverified {
        alg: header.alg,
        kid: header.kid,
        signing_input: &token[..second],
        payload: URL_SAFE_NO_PAD.decode(&token[first + 1..second]).ok()?,
        signature: URL_SAFE_NO_PAD.decode(&token[second + 1..]).ok()?,
    })
}

impl Unverified<'_> {
    /// Check the signature with `key`; on success return the claims.
    pub fn verify(self, key: &PublicKey) -> Option<Map<String, Value>> {
        let ok = match (self.alg.as_str(), key) {
            ("RS256", PublicKey::Rsa { n, e }) => RsaPublicKeyComponents { n, e }
                .verify(
                    &signature::RSA_PKCS1_2048_8192_SHA256,
                    self.signing_input,
                    &self.signature,
                )
                .is_ok(),
            ("ES256", PublicKey::P256(point)) => {
                UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, point)
                    .verify(self.signing_input, &self.signature)
                    .is_ok()
            }
            _ => false,
        };
        if !ok {
            return None;
        }
        match serde_json::from_slice(&self.payload).ok()? {
            Value::Object(claims) => Some(claims),
            _ => None,
        }
    }
}
