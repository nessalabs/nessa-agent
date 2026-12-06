use super::JsonFetch;
use crate::application::ports::{AccessError, PortFuture};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const ISSUER: &str = "https://idp.example";

pub struct Signer {
    pair: EcdsaKeyPair,
    pub kid: String,
}

impl Signer {
    pub fn new(kid: &str) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        Self {
            pair,
            kid: kid.into(),
        }
    }
    pub fn jwk(&self) -> Value {
        let point = self.pair.public_key().as_ref();
        json!({"kty": "EC", "crv": "P-256", "kid": self.kid, "use": "sig",
               "x": URL_SAFE_NO_PAD.encode(&point[1..33]), "y": URL_SAFE_NO_PAD.encode(&point[33..])})
    }
    pub fn sign_with(&self, header: Value, claims: Value) -> String {
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .unwrap();
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
    pub fn sign(&self, claims: Value) -> String {
        self.sign_with(json!({"alg": "ES256", "kid": self.kid}), claims)
    }
    pub fn sign_text(&self, header: &str, claims: &str) -> String {
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .unwrap();
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }
}

pub struct Provider {
    pub issuer: String,
    pub discovery: Value,
    pub jwks: std::sync::Mutex<Value>,
    pub reads: AtomicUsize,
}

impl JsonFetch for Provider {
    fn get<'a>(&'a self, url: &'a str) -> PortFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let issuer = &self.issuer;
            if url == format!("{issuer}/.well-known/openid-configuration") {
                return Ok(self.discovery.to_string().into_bytes());
            }
            if url == format!("{issuer}/jwks") {
                self.reads.fetch_add(1, Ordering::SeqCst);
                return Ok(self.jwks.lock().unwrap().to_string().into_bytes());
            }
            Err(AccessError::Unavailable)
        })
    }
}

impl Provider {
    pub fn serving(signers: &[&Signer]) -> std::sync::Arc<Self> {
        Self::serving_as(ISSUER, signers)
    }

    pub fn serving_as(issuer: &str, signers: &[&Signer]) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            issuer: issuer.to_owned(),
            discovery: json!({"issuer": issuer, "jwks_uri": format!("{issuer}/jwks")}),
            jwks: std::sync::Mutex::new(
                json!({"keys": signers.iter().map(|signer| signer.jwk()).collect::<Vec<_>>()}),
            ),
            reads: AtomicUsize::new(0),
        })
    }
}
