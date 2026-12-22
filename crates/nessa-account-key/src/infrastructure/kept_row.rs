use nessa_account_key_core::{Joining, LettingIn, Seen};
use nessa_cloud_contract::ApprovalShown;
use nessa_cloud_sealing::{
    from_text, from_text_32, to_text, AccountSecret, ApprovalNonce, Halves, SealingProblem,
    SealingSecret, SigningSecret,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use zeroize::Zeroizing;

use crate::domain::{
    Accepted, Answered, CodeHalves, ComparedDevice, EarlierKey, EarlierSecretHere, Held, Kept,
    KeptJoining, KeptLettingIn, OwnKey, SentYes, Settled,
};

struct SecretText(Zeroizing<String>);

impl SecretText {
    fn of(bytes: &[u8; 32]) -> Self {
        Self(Zeroizing::new(to_text(bytes)))
    }

    fn bytes(&self) -> Result<Zeroizing<Vec<u8>>, SealingProblem> {
        from_text(&self.0).map(Zeroizing::new)
    }
}

impl Serialize for SecretText {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for SecretText {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from).map(|text| Self(Zeroizing::new(text)))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AcceptedRow {
    version: u32,
    revision: u64,
    signature: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OwnKeyRow {
    version: u32,
    secret: SecretText,
    code_sealing: String,
    code_approver: String,
    earlier: Vec<EarlierKeyRow>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EarlierKeyRow {
    version: u32,
    secret: EarlierSecretRow,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum EarlierSecretRow {
    Open(SecretText),
    Unread,
    Lost,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HeldRow {
    key: OwnKeyRow,
    approved: Option<OwnKeyRow>,
    accepted: AcceptedRow,
    server_access: bool,
    devices: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AnswerRow {
    by: String,
    device_signing: String,
    nonce: String,
    version: u32,
    sealing: String,
    signing: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JoiningRow {
    request: String,
    nonce: SecretText,
    approval: Option<String>,
    expires_at_ms: u64,
    answer: Option<AnswerRow>,
    confirmed: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LettingInRow {
    approval: String,
    device: String,
    expires_at_ms: u64,
    counts_until_ms: u64,
    over: bool,
    answer_request: String,
    answer: AnswerRow,
    promise: String,
    shown: Option<ApprovalShown>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SentYesRow {
    approval: String,
    device: String,
    version: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SettledRow {
    version: u32,
    server_access: bool,
    doubts: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ComparedRow {
    device: String,
    signing: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct KeptRow {
    sealing: SecretText,
    signing: SecretText,
    compared: Vec<ComparedRow>,
    held: Option<HeldRow>,
    firsts: Vec<OwnKeyRow>,
    making: Vec<OwnKeyRow>,
    newest: Option<AcceptedRow>,
    sent_yes: Vec<SentYesRow>,
    joining: Option<JoiningRow>,
    letting_in: Vec<LettingInRow>,
    settled: Option<SettledRow>,
    doubts: u64,
}

pub(super) struct Damaged;

impl From<SealingProblem> for Damaged {
    fn from(_: SealingProblem) -> Self {
        Self
    }
}

impl From<serde_json::Error> for Damaged {
    fn from(_: serde_json::Error) -> Self {
        Self
    }
}

fn accepted_row(one: &Accepted) -> AcceptedRow {
    AcceptedRow {
        version: one.seen.version,
        revision: one.seen.revision,
        signature: one.signature.clone(),
    }
}

fn accepted(row: AcceptedRow) -> Accepted {
    Accepted {
        seen: Seen {
            version: row.version,
            revision: row.revision,
        },
        signature: row.signature,
    }
}

fn own_key_row(one: &OwnKey) -> OwnKeyRow {
    OwnKeyRow {
        version: one.version,
        secret: SecretText::of(one.secret.expose()),
        code_sealing: to_text(&one.code.sealing),
        code_approver: to_text(&one.code.approver),
        earlier: one
            .earlier
            .iter()
            .map(|one| EarlierKeyRow {
                version: one.version,
                secret: match &one.secret {
                    EarlierSecretHere::Open(one) => {
                        EarlierSecretRow::Open(SecretText::of(one.expose()))
                    }
                    EarlierSecretHere::Unread => EarlierSecretRow::Unread,
                    EarlierSecretHere::Lost => EarlierSecretRow::Lost,
                },
            })
            .collect(),
    }
}

fn own_key(row: OwnKeyRow) -> Result<OwnKey, Damaged> {
    Ok(OwnKey {
        version: row.version,
        secret: AccountSecret::read(&row.secret.bytes()?)?,
        code: CodeHalves {
            sealing: from_text_32(&row.code_sealing)?,
            approver: from_text_32(&row.code_approver)?,
        },
        earlier: row
            .earlier
            .into_iter()
            .map(|one| {
                Ok(EarlierKey {
                    version: one.version,
                    secret: match one.secret {
                        EarlierSecretRow::Open(one) => {
                            EarlierSecretHere::Open(AccountSecret::read(&one.bytes()?)?)
                        }
                        EarlierSecretRow::Unread => EarlierSecretHere::Unread,
                        EarlierSecretRow::Lost => EarlierSecretHere::Lost,
                    },
                })
            })
            .collect::<Result<_, Damaged>>()?,
    })
}

fn answer_row(one: &Answered) -> AnswerRow {
    AnswerRow {
        by: one.by.clone(),
        device_signing: to_text(&one.signing),
        nonce: to_text(&one.nonce),
        version: one.version,
        sealing: to_text(&one.halves.sealing),
        signing: to_text(&one.halves.signing),
    }
}

fn answered(row: AnswerRow) -> Result<Answered, Damaged> {
    Ok(Answered {
        by: row.by,
        signing: from_text_32(&row.device_signing)?,
        nonce: from_text_32(&row.nonce)?,
        version: row.version,
        halves: Halves {
            sealing: from_text_32(&row.sealing)?,
            signing: from_text_32(&row.signing)?,
        },
    })
}

fn joining_row(one: &KeptJoining) -> JoiningRow {
    let (answer, confirmed) = match &one.progress {
        Joining::Asked => (None, false),
        Joining::Answered { answer, confirmed } => (Some(answer_row(answer)), *confirmed),
    };
    JoiningRow {
        request: one.request.clone(),
        nonce: SecretText::of(one.nonce.expose()),
        approval: one.approval.clone(),
        expires_at_ms: one.expires_at_ms,
        answer,
        confirmed,
    }
}

fn joining(row: JoiningRow) -> Result<KeptJoining, Damaged> {
    let progress = match (row.answer, row.confirmed) {
        (None, false) => Joining::Asked,
        (None, true) => return Err(Damaged),
        (Some(answer), confirmed) => Joining::Answered {
            answer: answered(answer)?,
            confirmed,
        },
    };
    Ok(KeptJoining {
        request: row.request,
        nonce: ApprovalNonce::read(&row.nonce.bytes()?)?,
        approval: row.approval,
        expires_at_ms: row.expires_at_ms,
        progress,
    })
}

fn letting_in_row(one: &KeptLettingIn) -> LettingInRow {
    LettingInRow {
        approval: one.approval.clone(),
        device: one.device.clone(),
        expires_at_ms: one.expires_at_ms,
        counts_until_ms: one.counts_until_ms,
        over: one.over,
        answer_request: one.answer_request.clone(),
        answer: answer_row(&one.answer),
        promise: one.progress.promise().clone(),
        shown: one.progress.shown().cloned(),
    }
}

fn letting_in(row: LettingInRow) -> Result<KeptLettingIn, Damaged> {
    let progress = LettingIn::keeps(row.promise);
    Ok(KeptLettingIn {
        approval: row.approval,
        device: row.device,
        expires_at_ms: row.expires_at_ms,
        counts_until_ms: row.counts_until_ms,
        over: row.over,
        answer_request: row.answer_request,
        answer: answered(row.answer)?,
        progress: match row.shown {
            Some(shown) => progress.reads(shown, |_, _| true),
            None => progress,
        },
    })
}

pub(super) fn to_row(kept: &Kept) -> Result<Zeroizing<Vec<u8>>, Damaged> {
    let row = KeptRow {
        sealing: SecretText::of(kept.sealing.expose()),
        signing: SecretText::of(kept.signing.expose()),
        compared: kept
            .compared
            .iter()
            .map(|one| ComparedRow {
                device: one.device.clone(),
                signing: to_text(&one.signing),
            })
            .collect(),
        held: kept.held.as_ref().map(|held| HeldRow {
            key: own_key_row(&held.key),
            approved: held.approved.as_ref().map(own_key_row),
            accepted: accepted_row(&held.accepted),
            server_access: held.server_access,
            devices: held.devices.clone(),
        }),
        firsts: kept.firsts.iter().map(own_key_row).collect(),
        making: kept.making.iter().map(own_key_row).collect(),
        newest: kept.newest.as_ref().map(accepted_row),
        sent_yes: kept
            .sent_yes
            .iter()
            .map(|one| SentYesRow {
                approval: one.approval.clone(),
                device: one.device.clone(),
                version: one.version,
            })
            .collect(),
        joining: kept.joining.as_ref().map(joining_row),
        letting_in: kept.letting_in.iter().map(letting_in_row).collect(),
        settled: kept.settled.map(|one| SettledRow {
            version: one.version,
            server_access: one.server_access,
            doubts: one.doubts,
        }),
        doubts: kept.doubts,
    };
    Ok(Zeroizing::new(serde_json::to_vec(&row)?))
}

pub(super) fn from_row(bytes: &[u8]) -> Result<Kept, Damaged> {
    let row: KeptRow = serde_json::from_slice(bytes)?;
    Ok(Kept {
        sealing: SealingSecret::read(&row.sealing.bytes()?)?,
        signing: SigningSecret::read(&row.signing.bytes()?)?,
        compared: row
            .compared
            .into_iter()
            .map(|one| {
                Ok(ComparedDevice {
                    signing: from_text_32(&one.signing)?,
                    device: one.device,
                })
            })
            .collect::<Result<_, Damaged>>()?,
        held: match row.held {
            Some(held) => Some(Held {
                key: own_key(held.key)?,
                approved: held.approved.map(own_key).transpose()?,
                accepted: accepted(held.accepted),
                server_access: held.server_access,
                devices: held.devices,
            }),
            None => None,
        },
        firsts: row
            .firsts
            .into_iter()
            .map(own_key)
            .collect::<Result<_, _>>()?,
        making: row
            .making
            .into_iter()
            .map(own_key)
            .collect::<Result<_, _>>()?,
        newest: row.newest.map(accepted),
        sent_yes: row
            .sent_yes
            .into_iter()
            .map(|one| SentYes {
                approval: one.approval,
                device: one.device,
                version: one.version,
            })
            .collect(),
        joining: row.joining.map(joining).transpose()?,
        letting_in: row
            .letting_in
            .into_iter()
            .map(letting_in)
            .collect::<Result<_, _>>()?,
        settled: row.settled.map(|one| Settled {
            version: one.version,
            server_access: one.server_access,
            doubts: one.doubts,
        }),
        doubts: row.doubts,
    })
}
