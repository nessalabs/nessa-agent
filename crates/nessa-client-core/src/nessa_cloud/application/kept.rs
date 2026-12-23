use crate::nessa_cloud::domain::{
    CloudFailure, PhoneIdentity, PhoneRecord, Replaced, SeenComputer, Standing,
};
use nessa_cloud_client::DeviceToken;
use nessa_cloud_sealing::{from_text_32, to_text, SealingSecret, SigningSecret};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Item {
    device: String,
    signing: Zeroizing<String>,
    sealing: Zeroizing<String>,
    standing: KeptStanding,
    unheard_until_ms: Option<u64>,
    leaving: Vec<Zeroizing<String>>,
    seen: Vec<KeptComputer>,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "is",
    deny_unknown_fields,
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum KeptStanding {
    SignedOut {},
    SignedIn {
        token: Zeroizing<String>,
        maybe_replaced: bool,
    },
    EndedElsewhere {
        account: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct KeptComputer {
    account: String,
    device: String,
    signing: String,
    sequence: u64,
}

fn text_of(token: &DeviceToken) -> Zeroizing<String> {
    Zeroizing::new(token.as_str().to_owned())
}

pub(super) fn encode(record: &PhoneRecord) -> Result<Zeroizing<Vec<u8>>, CloudFailure> {
    let identity = &record.identity;
    let item = Item {
        device: identity.device.clone(),
        signing: Zeroizing::new(to_text(identity.signing.expose())),
        sealing: Zeroizing::new(to_text(identity.sealing.expose())),
        standing: match &record.standing {
            Standing::SignedOut => KeptStanding::SignedOut {},
            Standing::SignedIn { token, replaced } => KeptStanding::SignedIn {
                token: text_of(token),
                maybe_replaced: *replaced == Replaced::Maybe,
            },
            Standing::EndedElsewhere { account } => KeptStanding::EndedElsewhere {
                account: account.clone(),
            },
        },
        unheard_until_ms: record.unheard_until_ms,
        leaving: record.leaving.iter().map(text_of).collect(),
        seen: record
            .seen
            .iter()
            .map(|seen| KeptComputer {
                account: seen.account.clone(),
                device: seen.device.clone(),
                signing: to_text(&seen.signing),
                sequence: seen.sequence,
            })
            .collect(),
    };
    serde_json::to_vec(&item)
        .map(Zeroizing::new)
        .map_err(|_| CloudFailure::Store)
}

pub(super) fn decode(bytes: &[u8]) -> Option<PhoneRecord> {
    let item: Item = serde_json::from_slice(bytes).ok()?;
    let secret = |text: &str| from_text_32(text).ok().map(Zeroizing::new);
    let ours = |text: Zeroizing<String>| {
        DeviceToken::read(text.as_str())
            .ok()
            .filter(|token| token.device() == item.device)
    };
    Some(PhoneRecord {
        identity: PhoneIdentity {
            device: item.device.clone(),
            signing: SigningSecret::from_bytes(secret(&item.signing)?),
            sealing: SealingSecret::from_bytes(secret(&item.sealing)?),
        },
        standing: match item.standing {
            KeptStanding::SignedOut {} => Standing::SignedOut,
            KeptStanding::SignedIn {
                token,
                maybe_replaced,
            } => Standing::SignedIn {
                token: ours(token)?,
                replaced: if maybe_replaced {
                    Replaced::Maybe
                } else {
                    Replaced::No
                },
            },
            KeptStanding::EndedElsewhere { account } => Standing::EndedElsewhere { account },
        },
        unheard_until_ms: item.unheard_until_ms,
        leaving: item.leaving.into_iter().map(ours).collect::<Option<_>>()?,
        seen: item
            .seen
            .into_iter()
            .map(|seen| {
                Some(SeenComputer {
                    signing: from_text_32(&seen.signing).ok()?,
                    account: seen.account,
                    device: seen.device,
                    sequence: seen.sequence,
                })
            })
            .collect::<Option<_>>()?,
    })
}
