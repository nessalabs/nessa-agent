use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use nessa_aws::SecretValue;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair as _, ECDSA_P256_SHA256_FIXED_SIGNING};

const BEGIN: &str = "-----BEGIN EC PRIVATE KEY-----";
const END: &str = "-----END EC PRIVATE KEY-----";
const SECRET_BYTES: usize = 32;
const POINT_BYTES: usize = 65;
const BEFORE_SECRET: [u8; 7] = [0x30, 0x77, 0x02, 0x01, 0x01, 0x04, 0x20];
const BEFORE_POINT: [u8; 17] = [
    0xa0, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0xa1, 0x44, 0x03, 0x42,
    0x00,
];
const LINE: usize = 64;

pub struct DpopKey {
    pair: EcdsaKeyPair,
    pem: SecretValue,
}

fn unusable<T>(_: T) -> String {
    "the sign-in key is unusable".to_owned()
}

fn part(bytes: &[u8], from: usize, length: usize) -> Result<&[u8], String> {
    bytes.get(from..from + length).ok_or_else(|| unusable(()))
}

fn pem_of(secret: &[u8], point: &[u8]) -> SecretValue {
    let der = [&BEFORE_SECRET[..], secret, &BEFORE_POINT[..], point].concat();
    let text = STANDARD.encode(der);
    let mut pem = format!("{BEGIN}\n");
    for at in (0..text.len()).step_by(LINE) {
        pem.push_str(&text[at..text.len().min(at + LINE)]);
        pem.push('\n');
    }
    pem.push_str(END);
    pem.push('\n');
    SecretValue::new(pem)
}

impl DpopKey {
    pub fn fresh() -> Result<Self, String> {
        let document =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
                .map_err(unusable)?;
        let bytes = document.as_ref();
        let point = bytes
            .len()
            .checked_sub(POINT_BYTES)
            .ok_or_else(|| unusable(()))?;
        Self::of(
            part(bytes, 36, SECRET_BYTES)?,
            part(bytes, point, POINT_BYTES)?,
        )
    }

    fn of(secret: &[u8], point: &[u8]) -> Result<Self, String> {
        let pair = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            secret,
            point,
            &SystemRandom::new(),
        )
        .map_err(unusable)?;
        Ok(Self {
            pair,
            pem: pem_of(secret, point),
        })
    }

    pub fn from_pem(pem: &str) -> Result<Self, String> {
        let inside = pem
            .split_once(BEGIN)
            .and_then(|(_, rest)| rest.split_once(END))
            .map(|(inside, _)| inside)
            .ok_or_else(|| unusable(()))?;
        let text: String = inside.split_whitespace().collect();
        let der = STANDARD.decode(text).map_err(unusable)?;
        let after_secret = BEFORE_SECRET.len() + SECRET_BYTES;
        let known = part(&der, 0, BEFORE_SECRET.len())? == BEFORE_SECRET
            && part(&der, after_secret, BEFORE_POINT.len())? == BEFORE_POINT
            && der.len() == after_secret + BEFORE_POINT.len() + POINT_BYTES;
        if !known {
            return Err(unusable(()));
        }
        Self::of(
            part(&der, BEFORE_SECRET.len(), SECRET_BYTES)?,
            part(&der, after_secret + BEFORE_POINT.len(), POINT_BYTES)?,
        )
    }

    pub fn pem(&self) -> &SecretValue {
        &self.pem
    }

    pub fn proof(&self, url: &str, at_ms: u64) -> Result<String, String> {
        let mut id = [0u8; 16];
        getrandom::fill(&mut id).map_err(unusable)?;
        let point = self.pair.public_key().as_ref();
        let header = serde_json::json!({
            "typ": "dpop+jwt",
            "alg": "ES256",
            "jwk": {
                "kty": "EC",
                "crv": "P-256",
                "x": URL_SAFE_NO_PAD.encode(part(point, 1, 32)?),
                "y": URL_SAFE_NO_PAD.encode(part(point, 33, 32)?),
            },
        });
        let claims = serde_json::json!({
            "jti": URL_SAFE_NO_PAD.encode(id),
            "htm": "POST",
            "htu": url,
            "iat": at_ms / 1000,
        });
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), signed.as_bytes())
            .map_err(unusable)?;
        Ok(format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};

    const FROM_OPENSSL: &str = "-----BEGIN EC PRIVATE KEY-----
MHcCAQEEIL3LM34Z+Hj1D2o/GmmedhJjgWri42zCd9jCFZkLJajVoAoGCCqGSM49
AwEHoUQDQgAEH2TsY4Ok5ex2lfC8QMe69oXBr0PfzzNxVuw0Xu2UO/YRTyoJxXCi
U2XTFkyXt2arlncL5ZlOvS42/raWZZrMhg==
-----END EC PRIVATE KEY-----
";

    #[test]
    fn spec_awssign_004_the_key_is_kept_the_way_aws_tools_read_it() {
        let read = DpopKey::from_pem(FROM_OPENSSL).expect("a key openssl made");
        assert_eq!(read.pem().expose(), FROM_OPENSSL);
        let fresh = DpopKey::fresh().expect("a key");
        let again = DpopKey::from_pem(fresh.pem().expose()).expect("the same key");
        assert_eq!(
            fresh.pair.public_key().as_ref(),
            again.pair.public_key().as_ref()
        );
        for broken in [
            "",
            BEGIN,
            "-----BEGIN EC PRIVATE KEY-----\nAAAA\n-----END EC PRIVATE KEY-----",
        ] {
            assert!(DpopKey::from_pem(broken).is_err(), "{broken}");
        }
    }

    #[test]
    fn spec_awssign_004_a_proof_is_signed_by_the_key_it_names() {
        let key = DpopKey::fresh().expect("a key");
        let proof = key.proof("https://aws/v1/token", 5_999).expect("a proof");
        let parts: Vec<&str> = proof.split('.').collect();
        let json = |text: &str| -> serde_json::Value {
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).unwrap()).unwrap()
        };
        assert_eq!(json(parts[1])["iat"], 5);
        assert_eq!(json(parts[1])["htu"], "https://aws/v1/token");
        let jwk = &json(parts[0])["jwk"];
        let coordinate = |name: &str| URL_SAFE_NO_PAD.decode(jwk[name].as_str().unwrap()).unwrap();
        let point = [&[4u8][..], &coordinate("x"), &coordinate("y")].concat();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
            .verify(
                format!("{}.{}", parts[0], parts[1]).as_bytes(),
                &URL_SAFE_NO_PAD.decode(parts[2]).unwrap(),
            )
            .expect("the named key signed it");
    }
}
