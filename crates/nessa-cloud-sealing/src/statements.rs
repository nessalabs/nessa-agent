use nessa_cloud_contract::{
    AccountKeyHolder, AccountKeyLock, AccountPublicKey, ContentsDigest, DeviceKind, EarlierSecret,
    KeyHolder, KeyRef, KeyUse, LockedKey, ServerAccess,
};

use crate::{
    bound, from_text,
    text::{digest_bytes, digest_text},
    Field, SealingProblem,
};

fn lock_fields(lock: &AccountKeyLock) -> Result<Vec<u8>, SealingProblem> {
    let locked = from_text(&lock.locked)?;
    Ok(match &lock.holder {
        AccountKeyHolder::Device {
            device,
            sealing,
            signing,
            introductions,
        } => bound(&[
            Field::Text("device"),
            Field::Text(device),
            Field::Bytes(&from_text(sealing)?),
            Field::Bytes(&from_text(signing)?),
            Field::Bytes(&each(introductions, |one| {
                Ok(bound(&[
                    Field::Bytes(&from_text(&one.by)?),
                    Field::Bytes(&from_text(&one.signature)?),
                ]))
            })?),
            Field::Bytes(&locked),
        ]),
        AccountKeyHolder::Recovery { sealing } => bound(&[
            Field::Text("recovery"),
            Field::Bytes(&from_text(sealing)?),
            Field::Bytes(&locked),
        ]),
        AccountKeyHolder::Nessa { sealing } => bound(&[
            Field::Text("nessa"),
            Field::Bytes(&from_text(sealing)?),
            Field::Bytes(&locked),
        ]),
        AccountKeyHolder::Password {
            salt,
            memory_kib,
            passes,
            lanes,
        } => bound(&[
            Field::Text("password"),
            Field::Bytes(&from_text(salt)?),
            Field::Number((*memory_kib).into()),
            Field::Number((*passes).into()),
            Field::Number((*lanes).into()),
            Field::Bytes(&locked),
        ]),
    })
}

fn each<Item>(
    items: &[Item],
    one: impl Fn(&Item) -> Result<Vec<u8>, SealingProblem>,
) -> Result<Vec<u8>, SealingProblem> {
    let parts = items.iter().map(one).collect::<Result<Vec<_>, _>>()?;
    Ok(bound(
        &parts
            .iter()
            .map(|part| Field::Bytes(part))
            .collect::<Vec<_>>(),
    ))
}

fn public_fields(
    key: &AccountPublicKey,
    own: impl FnOnce(&[Field<'_>]) -> Vec<u8>,
) -> Result<Vec<u8>, SealingProblem> {
    let approver = from_text(key.approver.as_deref().unwrap_or_default())?;
    let follows = key.follows.as_ref();
    Ok(own(&[
        Field::Text(&key.account),
        Field::Number(key.version.into()),
        Field::Bytes(&from_text(&key.sealing)?),
        Field::Bytes(&from_text(&key.signing)?),
        Field::Bytes(&approver),
        follows.map_or(Field::Bytes(&[]), |one| Field::Number(one.version.into())),
    ]))
}

pub fn account_key_statement(
    public_key: &AccountPublicKey,
    revision: u64,
    server_access: ServerAccess,
    earlier: &[EarlierSecret],
    locks: &[AccountKeyLock],
) -> Result<Vec<u8>, SealingProblem> {
    let earlier = each(earlier, |one| {
        Ok(bound(&[
            Field::Number(one.version.into()),
            Field::Bytes(&from_text(&one.locked)?),
        ]))
    })?;
    let locks = each(locks, lock_fields)?;
    public_fields(public_key, |key| {
        let mut fields = vec![Field::Text("nessa-account-key/v1")];
        fields.extend_from_slice(key);
        fields.extend([
            Field::Number(revision),
            Field::Text(match server_access {
                ServerAccess::Off => "off",
                ServerAccess::On => "on",
            }),
            Field::Bytes(&earlier),
            Field::Bytes(&locks),
        ]);
        bound(&fields)
    })
}

pub fn next_account_key_statement(next: &AccountPublicKey) -> Result<Vec<u8>, SealingProblem> {
    public_fields(next, |key| {
        let mut fields = vec![Field::Text("nessa-next-account-key/v1")];
        fields.extend_from_slice(key);
        bound(&fields)
    })
}

#[derive(Clone, Copy, Debug)]
pub struct DeviceStatement<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub sealing: &'a [u8; 32],
    pub signing: &'a [u8; 32],
}

pub fn device_statement(one: DeviceStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-device/v1"),
        Field::Text(one.account),
        Field::Text(one.device),
        Field::Bytes(one.sealing),
        Field::Bytes(one.signing),
    ])
}

#[derive(Clone, Copy, Debug)]
pub struct RequestStatement<'a> {
    pub audience: &'a str,
    pub token: &'a str,
    pub method: &'a str,
    pub target: &'a str,
    pub sent_at_ms: u64,
    pub body_hash: &'a [u8; 32],
}

pub fn request_statement(request: RequestStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-request/v1"),
        Field::Text(request.audience),
        Field::Text(request.token),
        Field::Text(request.method),
        Field::Text(request.target),
        Field::Number(request.sent_at_ms),
        Field::Bytes(request.body_hash),
    ])
}

#[derive(Clone, Copy, Debug)]
pub struct SigningInDevice<'a> {
    pub device: &'a str,
    pub kind: DeviceKind,
    pub name: &'a str,
    pub signing: &'a [u8; 32],
    pub sealing: &'a [u8; 32],
}

pub fn device_kind_text(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Computer => "computer",
        DeviceKind::Phone => "phone",
        DeviceKind::Browser => "browser",
    }
}

impl SigningInDevice<'_> {
    fn fields(&self) -> [Field<'_>; 5] {
        [
            Field::Text(self.device),
            Field::Text(device_kind_text(self.kind)),
            Field::Text(self.name),
            Field::Bytes(self.signing),
            Field::Bytes(self.sealing),
        ]
    }
}

pub fn sign_in_promise(device: SigningInDevice<'_>) -> String {
    let mut fields = vec![Field::Text("nessa-sign-in-promise/v1")];
    fields.extend(device.fields());
    digest_text(&bound(&fields))
}

pub fn sign_in_statement(audience: &str, code: &str, device: SigningInDevice<'_>) -> Vec<u8> {
    let mut fields = vec![
        Field::Text("nessa-sign-in/v1"),
        Field::Text(audience),
        Field::Text(code),
    ];
    fields.extend(device.fields());
    bound(&fields)
}

#[derive(Clone, Copy, Debug)]
pub struct ReachStatement<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub relay: &'a str,
    pub native_key: &'a [u8; 32],
    pub sequence: u64,
}

pub fn reach_statement(reach: ReachStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-device-reach/v1"),
        Field::Text(reach.account),
        Field::Text(reach.device),
        Field::Text(reach.relay),
        Field::Bytes(reach.native_key),
        Field::Number(reach.sequence),
    ])
}

#[derive(Clone, Copy, Debug)]
pub struct IntroductionStatement<'a> {
    pub account: &'a str,
    pub device: &'a str,
    pub sign_in: &'a str,
    pub native_key: &'a [u8; 32],
    pub pairing_key: &'a [u8; 32],
    pub attempt: &'a [u8; 16],
    pub issued_at_ms: u64,
    pub name: &'a str,
    pub platform: &'a str,
}

pub fn introduction_statement(introduction: IntroductionStatement<'_>) -> Vec<u8> {
    bound(&[
        Field::Text("nessa-device-introduction/v1"),
        Field::Text(introduction.account),
        Field::Text(introduction.device),
        Field::Text(introduction.sign_in),
        Field::Bytes(introduction.native_key),
        Field::Bytes(introduction.pairing_key),
        Field::Bytes(introduction.attempt),
        Field::Number(introduction.issued_at_ms),
        Field::Text(introduction.name),
        Field::Text(introduction.platform),
    ])
}

fn holder_fields(held: &LockedKey) -> Result<Vec<u8>, SealingProblem> {
    let locked = from_text(&held.locked)?;
    Ok(match &held.holder {
        KeyHolder::Account {
            account,
            account_key_version,
            sealing,
            signing,
        } => bound(&[
            Field::Text("account"),
            Field::Text(account),
            Field::Number((*account_key_version).into()),
            Field::Bytes(&from_text(sealing)?),
            Field::Bytes(&from_text(signing)?),
            Field::Bytes(&locked),
        ]),
        KeyHolder::Server { master_key } => bound(&[
            Field::Text("server"),
            Field::Text(master_key),
            Field::Bytes(&locked),
        ]),
    })
}

pub fn artifact_key_statement(
    owner: &str,
    key: &KeyRef,
    key_use: KeyUse,
    revision: u64,
    holders: &[LockedKey],
) -> Result<Vec<u8>, SealingProblem> {
    let held = holders
        .iter()
        .map(holder_fields)
        .collect::<Result<Vec<_>, _>>()?;
    let mut fields = vec![
        Field::Text("nessa-artifact-key/v1"),
        Field::Text(owner),
        Field::Text(&key.key),
        Field::Number(key.version.into()),
        Field::Text(match key_use {
            KeyUse::Copy => "copy",
            KeyUse::Page => "page",
        }),
        Field::Number(revision),
    ];
    fields.extend(held.iter().map(|one| Field::Bytes(one)));
    Ok(bound(&fields))
}

#[derive(Clone, Copy, Debug)]
pub struct CopyStatement<'a> {
    pub owner: &'a str,
    pub gateway: &'a str,
    pub artifact: &'a str,
    pub revision: u64,
    pub key: &'a KeyRef,
    pub account_key_version: u32,
    pub details: &'a str,
    pub contents: &'a ContentsDigest,
}

pub fn copy_statement(copy: CopyStatement<'_>) -> Result<Vec<u8>, SealingProblem> {
    Ok(bound(&[
        Field::Text("nessa-copy/v1"),
        Field::Text(copy.owner),
        Field::Text(copy.gateway),
        Field::Text(copy.artifact),
        Field::Number(copy.revision),
        Field::Text(&copy.key.key),
        Field::Number(copy.key.version.into()),
        Field::Number(copy.account_key_version.into()),
        Field::Bytes(&from_text(copy.details)?),
        Field::Bytes(&digest_bytes(copy.contents)?),
    ]))
}
