use crate::nessa_cloud::domain::{CloudAccount, CloudFailure, PhoneKey};
use nessa_protocol::nessa_cloud::{decode_hex_32, encode_hex};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

/// The one keychain item: the account key and the account it signs for,
/// kept together so neither outlives the other, with the sequence number of
/// the phone's last directory record.
pub(super) struct Kept {
    pub(super) key: PhoneKey,
    pub(super) account: CloudAccount,
    pub(super) seq: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct KeptItem {
    seed: String,
    user_id: String,
    username: Option<String>,
    email: Option<String>,
    tier: String,
    expires_at: u64,
    phone_token: String,
    seq: u64,
}

impl Drop for KeptItem {
    fn drop(&mut self) {
        self.seed.zeroize();
    }
}

impl Kept {
    pub(super) fn encode(&self) -> Result<Zeroizing<Vec<u8>>, CloudFailure> {
        let item = KeptItem {
            seed: encode_hex(self.key.seed()),
            user_id: self.account.user_id.clone(),
            username: self.account.username.clone(),
            email: self.account.email.clone(),
            tier: self.account.tier.clone(),
            expires_at: self.account.expires_at_s,
            phone_token: self.account.phone_token.clone(),
            seq: self.seq,
        };
        serde_json::to_vec(&item)
            .map(Zeroizing::new)
            .map_err(|_| CloudFailure::Store)
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self, CloudFailure> {
        let item: KeptItem = serde_json::from_slice(bytes).map_err(|_| CloudFailure::Store)?;
        let seed = Zeroizing::new(decode_hex_32(&item.seed).ok_or(CloudFailure::Store)?);
        Ok(Self {
            key: PhoneKey::from_seed(seed)?,
            account: CloudAccount {
                user_id: item.user_id.clone(),
                username: item.username.clone(),
                email: item.email.clone(),
                tier: item.tier.clone(),
                expires_at_s: item.expires_at,
                phone_token: item.phone_token.clone(),
            },
            seq: item.seq,
        })
    }
}
