use std::sync::Mutex;

use async_trait::async_trait;
use nessa_cloud_client::{stand_in::StandInCloud, DeviceCard, DeviceToken};
use nessa_cloud_contract::{DeviceKind, DeviceTokenClaims};
use nessa_cloud_sealing::{public_half, signing_half, to_text, SealingSecret, SigningSecret};
use ring::digest::{digest, SHA256};
use zeroize::Zeroizing;

use crate::application::{hold, Session, SignIn, SignIns, StoreProblem};
use crate::domain::DeviceKeys;

#[must_use]
pub fn keys_of(device: &str) -> DeviceKeys {
    let secret = |of: &str| {
        let hash = digest(&SHA256, format!("{of} of {device}").as_bytes());
        let mut bytes = Zeroizing::new([0; 32]);
        bytes.copy_from_slice(hash.as_ref());
        bytes
    };
    DeviceKeys {
        signing: SigningSecret::from_bytes(secret("signing")),
        sealing: SealingSecret::from_bytes(secret("sealing")),
    }
}

#[must_use]
pub fn token_of(account: &str, device: &str) -> DeviceToken {
    let claims = DeviceTokenClaims {
        account: account.to_owned(),
        device: device.to_owned(),
        sign_in: format!("sign_in_{:032x}", 1),
        issued_at_ms: 1,
    };
    let claims = serde_json::to_vec(&claims).expect("claims are JSON");
    let token = format!("{}.{}", to_text(&claims), to_text(&[0; 64]));
    DeviceToken::read(token).expect("a token of the right form")
}

#[must_use]
pub fn sign_in_of(account: &str, device: &str) -> SignIn {
    SignIn {
        session: Session {
            account: account.to_owned(),
            device: device.to_owned(),
        },
        person: "person".to_owned(),
        token: token_of(account, device),
        keys: keys_of(device),
    }
}

#[must_use]
pub fn signs_in_at(cloud: &StandInCloud, account: &str, device: &str) -> SignIn {
    let own = keys_of(device);
    let card = DeviceCard {
        device: device.to_owned(),
        kind: DeviceKind::Computer,
        name: "A computer".to_owned(),
        signing: signing_half(&own.signing),
        sealing: public_half(&own.sealing).expect("a usable key"),
    };
    SignIn {
        token: cloud.sign_in(account, &card),
        ..sign_in_of(account, device)
    }
}

pub struct StandInSignIns {
    generation: Mutex<Option<u64>>,
    sign_in: Mutex<Option<SignIn>>,
    refused: Mutex<Vec<DeviceToken>>,
}

impl StandInSignIns {
    #[must_use]
    pub fn of(sign_in: Option<SignIn>) -> Self {
        Self {
            generation: Mutex::new(Some(1)),
            sign_in: Mutex::new(sign_in),
            refused: Mutex::default(),
        }
    }

    pub fn refusals(&self) -> Vec<DeviceToken> {
        hold(&self.refused).clone()
    }

    pub fn opens(&self, generation: Option<u64>) {
        *hold(&self.generation) = generation;
    }

    pub fn now(&self, sign_in: Option<SignIn>) {
        *hold(&self.sign_in) = sign_in;
    }
}

#[async_trait]
impl SignIns for StandInSignIns {
    fn generation(&self) -> Option<u64> {
        *hold(&self.generation)
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        let generation = self.generation().ok_or(StoreProblem::Locked)?;
        let sign_in = hold(&self.sign_in).clone();
        Ok(sign_in.map(|sign_in| (generation, sign_in)))
    }

    async fn keeps(&self, generation: u64, renewed: &DeviceToken) -> Result<(), StoreProblem> {
        if self.generation() != Some(generation) {
            return Err(StoreProblem::Locked);
        }
        if let Some(sign_in) = &mut *hold(&self.sign_in) {
            sign_in.token = renewed.clone();
        }
        Ok(())
    }

    fn refused(&self, _: u64, token: &DeviceToken) {
        hold(&self.refused).push(token.clone());
    }
}
