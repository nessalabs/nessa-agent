use std::time::Duration;

use base64::Engine;
use nessa_github::application::AppPrivateKey;
use nessa_github_access::AppJwtSigner;
use ring::rand::SystemRandom;
use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};

const JWT_BACKDATE: Duration = Duration::from_secs(60);
const JWT_LIFETIME: Duration = Duration::from_secs(9 * 60);

pub struct RsaAppJwt;

impl AppJwtSigner for RsaAppJwt {
    fn sign(&self, key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String> {
        app_jwt(key, app_id, now)
    }
}

fn app_jwt(key: &AppPrivateKey, app_id: u64, now: Duration) -> Option<String> {
    let pair = key_pair(key.expose())?;
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let header = engine.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let issued = now.checked_sub(JWT_BACKDATE)?.as_secs();
    let expires = (now + JWT_LIFETIME).as_secs();
    let claims = engine.encode(format!(
        r#"{{"iat":{issued},"exp":{expires},"iss":"{app_id}"}}"#
    ));
    let signed = format!("{header}.{claims}");
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signed.as_bytes(),
        &mut signature,
    )
    .ok()?;
    Some(format!("{signed}.{}", engine.encode(signature)))
}

fn key_pair(pem: &str) -> Option<RsaKeyPair> {
    let (label, der) = pem_block(pem)?;
    match label.as_str() {
        "RSA PRIVATE KEY" => RsaKeyPair::from_der(&der).ok(),
        "PRIVATE KEY" => RsaKeyPair::from_pkcs8(&der).ok(),
        _ => None,
    }
}

fn pem_block(pem: &str) -> Option<(String, Vec<u8>)> {
    let mut lines = pem.lines().map(str::trim).filter(|line| !line.is_empty());
    let label = lines
        .next()?
        .strip_prefix("-----BEGIN ")?
        .strip_suffix("-----")?
        .to_owned();
    let end = format!("-----END {label}-----");
    let mut body = String::new();
    for line in lines.by_ref() {
        if line == end {
            return base64::engine::general_purpose::STANDARD
                .decode(body)
                .ok()
                .map(|der| (label, der));
        }
        body.push_str(line);
    }
    None
}
