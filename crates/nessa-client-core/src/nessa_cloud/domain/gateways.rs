use nessa_protocol::nessa_cloud::{
    decode_hex_32,
    devices::{DeviceKind, ListedDevice},
    tokens::verify_admission_token,
};
use std::collections::HashMap;

/// A gateway the directory listed for this phone's account, accepted only
/// after every check in [`accepted_gateways`]. It grants nothing: the
/// gateway's owner still approves the phone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CloudGateway {
    account_key: [u8; 32],
    native_key: [u8; 32],
    name: String,
    platform: String,
    relay: Option<String>,
    seq: u64,
    updated_at_s: u64,
}

impl CloudGateway {
    /// The gateway's Nessa Cloud account key `A_m`.
    pub fn account_key(&self) -> [u8; 32] {
        self.account_key
    }
    /// The gateway's native key `K`, which the phone pins for TLS and asks
    /// the relay for.
    pub fn native_key(&self) -> [u8; 32] {
        self.native_key
    }
    /// The name the gateway shows for itself.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The gateway's platform.
    pub fn platform(&self) -> &str {
        &self.platform
    }
    /// The relay the gateway is served through, as `host:port`.
    pub fn relay(&self) -> Option<&str> {
        self.relay.as_deref()
    }
    /// The record's sequence number.
    pub fn seq(&self) -> u64 {
        self.seq
    }
    /// When the directory last stored the record, in Unix seconds.
    pub fn updated_at_s(&self) -> u64 {
        self.updated_at_s
    }
}

/// The highest record sequence number accepted for each gateway account
/// key, so a directory cannot hand back an older record once a newer one
/// was seen.
#[derive(Debug, Default)]
pub struct SeenRecords {
    highest: HashMap<[u8; 32], u64>,
}

impl SeenRecords {
    fn admits(&self, account_key: &[u8; 32], seq: u64) -> bool {
        self.highest
            .get(account_key)
            .is_none_or(|highest| seq >= *highest)
    }
    fn note(&mut self, account_key: [u8; 32], seq: u64) {
        let highest = self.highest.entry(account_key).or_insert(seq);
        *highest = (*highest).max(seq);
    }
}

/// The gateways in `listed` this phone accepts for `user_id`, in listed
/// order. A record is accepted only when its attestation verifies under the
/// pinned `issuer` and has not expired at `now_s`, names this user and the
/// record's account key, both record signatures verify, it is a gateway's
/// record, its fields pass the record rules, and its sequence number is not
/// below one already seen for that key. Every other record is dropped
/// without a word.
pub fn accepted_gateways(
    listed: &[ListedDevice],
    user_id: &str,
    issuer: &[u8; 32],
    now_s: u64,
    seen: &mut SeenRecords,
) -> Vec<CloudGateway> {
    listed
        .iter()
        .filter_map(|device| {
            let gateway = verified(device, user_id, issuer, now_s)?;
            if !seen.admits(&gateway.account_key, gateway.seq) {
                return None;
            }
            seen.note(gateway.account_key, gateway.seq);
            Some(gateway)
        })
        .collect()
}

fn verified(
    device: &ListedDevice,
    user_id: &str,
    issuer: &[u8; 32],
    now_s: u64,
) -> Option<CloudGateway> {
    if device.kind != DeviceKind::Gateway {
        return None;
    }
    let claims = verify_admission_token(&device.attestation, issuer).ok()?;
    if claims.exp <= now_s || claims.user_id != user_id {
        return None;
    }
    let (record, account_signature, native_signature) = device.record(user_id)?;
    if decode_hex_32(&claims.gateway_key)? != record.account_key
        || record.kind != DeviceKind::Gateway
        || record.validate().is_err()
        || !record.verify_account_signature(&account_signature)
        || !record.verify_native_signature(&native_signature?)
    {
        return None;
    }
    Some(CloudGateway {
        account_key: record.account_key,
        native_key: record.native_key?,
        name: record.name,
        platform: record.platform,
        relay: record.relay,
        seq: record.seq,
        updated_at_s: device.updated_at,
    })
}
