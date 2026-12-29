use std::collections::BTreeSet;

use super::{halves_of, CodeHalves, DeviceCard, OwnKey};
use nessa_account_key_core::Seen;
use nessa_cloud_contract::{
    AccountKey, AccountKeyHolder, AccountKeyLock, AccountPublicKey, DeviceIntroduction,
    EarlierSecret, FollowedKey, OpenedAccountKey, SaveAccountKeyRequest, ServerAccess,
};
use nessa_cloud_sealing::{
    account_key_statement, from_text, from_text_32, lock_account_secret,
    next_account_key_statement, open_account_secret, public_half, signed_by, to_text, AccountKeys,
    AccountSecret, AccountSecretFor, AccountSecretLock, Entropy, Halves, SealingProblem,
    SealingSecret,
};

#[derive(Clone, Debug)]
pub struct Draft {
    pub base: Option<u64>,
    pub public_key: AccountPublicKey,
    pub server_access: ServerAccess,
    pub earlier: Vec<EarlierSecret>,
    pub locks: Vec<AccountKeyLock>,
}

impl Draft {
    #[must_use]
    pub fn of(record: &AccountKey) -> Self {
        Self {
            base: Some(record.revision),
            public_key: record.public_key.clone(),
            server_access: record.server_access,
            earlier: record.earlier.clone(),
            locks: record.locks.clone(),
        }
    }

    pub fn goes_by(
        &mut self,
        entropy: &dyn Entropy,
        own: &OwnKey,
        mine: &DeviceCard,
    ) -> Result<(), SealingProblem> {
        let account = self.public_key.account.clone();
        self.earlier = lock_earlier(
            entropy,
            &account,
            self.public_key.version,
            &own.secret,
            own,
            &self.earlier,
        )?;
        let is_mine = |lock: &AccountKeyLock| device_of(lock) == Some(&mine.device);
        let introductions = match self.locks.iter().find(|lock| is_mine(lock)) {
            Some(AccountKeyLock {
                holder: AccountKeyHolder::Device { introductions, .. },
                ..
            }) => introductions.clone(),
            _ => Vec::new(),
        };
        self.locks.retain(|lock| !is_mine(lock));
        let version = self.public_key.version;
        let lock = device_lock(entropy, &account, version, &own.secret, mine, introductions)?;
        self.locks.push(lock);
        Ok(())
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.base.unwrap_or(0).saturating_add(1)
    }

    pub fn sign(
        self,
        request_id: String,
        keys: &AccountKeys,
    ) -> Result<SaveAccountKeyRequest, SealingProblem> {
        let statement = account_key_statement(
            &self.public_key,
            self.revision(),
            self.server_access,
            &self.earlier,
            &self.locks,
        )?;
        Ok(SaveAccountKeyRequest {
            request_id,
            revision: self.base,
            signature: to_text(&keys.sign(&statement)),
            public_key: self.public_key,
            server_access: self.server_access,
            earlier: self.earlier,
            locks: self.locks,
        })
    }
}

fn lock_earlier(
    entropy: &dyn Entropy,
    account: &str,
    newest: u32,
    secret: &AccountSecret,
    own: &OwnKey,
    before: &[EarlierSecret],
) -> Result<Vec<EarlierSecret>, SealingProblem> {
    let sealing = AccountKeys::of(secret)?.halves().sealing;
    let earlier = own.earlier.iter().map(|one| one.version);
    let itself = (own.version != newest).then_some(own.version);
    earlier
        .chain(itself)
        .map(|version| {
            let one = own.secret_of(version);
            let stored = before.iter().find(|one| one.version == version);
            if let (None, Some(stored)) = (one, stored) {
                return Ok(stored.clone());
            }
            let (one, sealing) = match one {
                Some(one) => (one.clone(), sealing),
                None => {
                    let nobodys = AccountSecret::random(entropy)?;
                    let half = AccountKeys::of(&nobodys)?.halves().sealing;
                    (nobodys, half)
                }
            };
            let lock = AccountSecretLock {
                account,
                version,
                holder: AccountSecretFor::Newest(newest),
            };
            Ok(EarlierSecret {
                version,
                locked: lock_account_secret(entropy, &one, lock, &sealing)?,
            })
        })
        .collect()
}

fn public_key(account: &str, version: u32, halves: &Halves, code: &CodeHalves) -> AccountPublicKey {
    AccountPublicKey {
        account: account.to_owned(),
        version,
        sealing: to_text(&halves.sealing),
        signing: to_text(&halves.signing),
        approver: Some(to_text(&code.approver)),
        follows: None,
    }
}

pub fn device_lock(
    entropy: &dyn Entropy,
    account: &str,
    version: u32,
    secret: &AccountSecret,
    card: &DeviceCard,
    introductions: Vec<DeviceIntroduction>,
) -> Result<AccountKeyLock, SealingProblem> {
    Ok(AccountKeyLock {
        holder: AccountKeyHolder::Device {
            device: card.device.clone(),
            sealing: to_text(&card.sealing),
            signing: to_text(&card.signing),
            introductions,
        },
        locked: lock_account_secret(
            entropy,
            secret,
            AccountSecretLock {
                account,
                version,
                holder: AccountSecretFor::Device(&card.device),
            },
            &card.sealing,
        )?,
    })
}

pub fn nessa_lock(
    entropy: &dyn Entropy,
    account: &str,
    version: u32,
    secret: &AccountSecret,
    half: &[u8; 32],
) -> Result<AccountKeyLock, SealingProblem> {
    Ok(AccountKeyLock {
        holder: AccountKeyHolder::Nessa {
            sealing: to_text(half),
        },
        locked: lock_account_secret(
            entropy,
            secret,
            AccountSecretLock {
                account,
                version,
                holder: AccountSecretFor::Nessa,
            },
            half,
        )?,
    })
}

pub fn is_nessas(lock: &AccountKeyLock) -> bool {
    matches!(lock.holder, AccountKeyHolder::Nessa { .. })
}

pub fn nessa_half(record: &AccountKey) -> Result<Option<[u8; 32]>, SealingProblem> {
    let half = record.locks.iter().find_map(|lock| match &lock.holder {
        AccountKeyHolder::Nessa { sealing } => Some(from_text_32(sealing)),
        _ => None,
    });
    half.transpose()
}

pub fn with_nessa(
    entropy: &dyn Entropy,
    record: &AccountKey,
    secret: &AccountSecret,
    half: Option<&[u8; 32]>,
) -> Result<Draft, SealingProblem> {
    let mut draft = Draft::of(record);
    draft.locks.retain(|lock| !is_nessas(lock));
    if let Some(half) = half {
        let AccountPublicKey {
            account, version, ..
        } = &record.public_key;
        draft
            .locks
            .push(nessa_lock(entropy, account, *version, secret, half)?);
    }
    Ok(draft)
}

pub fn opened_by_nessa(
    record: &AccountKey,
    card: &DeviceCard,
    sealing: &SealingSecret,
    opened: &OpenedAccountKey,
) -> Result<AccountSecret, SealingProblem> {
    let AccountPublicKey {
        account, version, ..
    } = &record.public_key;
    if opened.device != card.device || opened.version != *version {
        return Err(SealingProblem::CannotOpen);
    }
    let secret = open_account_secret(
        sealing,
        AccountSecretLock {
            account,
            version: *version,
            holder: AccountSecretFor::Device(&card.device),
        },
        &opened.locked,
    )?;
    if same_key(record, &AccountKeys::of(&secret)?.halves())? {
        Ok(secret)
    } else {
        Err(SealingProblem::CannotOpen)
    }
}

fn recovery_lock(
    entropy: &dyn Entropy,
    account: &str,
    version: u32,
    secret: &AccountSecret,
    half: &[u8; 32],
) -> Result<AccountKeyLock, SealingProblem> {
    Ok(AccountKeyLock {
        holder: AccountKeyHolder::Recovery {
            sealing: to_text(half),
        },
        locked: lock_account_secret(
            entropy,
            secret,
            AccountSecretLock {
                account,
                version,
                holder: AccountSecretFor::Recovery,
            },
            half,
        )?,
    })
}

pub fn first_record(
    entropy: &dyn Entropy,
    account: &str,
    own: &OwnKey,
    before: Option<Seen>,
    device: &DeviceCard,
    nessa: Option<&[u8; 32]>,
) -> Result<Draft, SealingProblem> {
    let OwnKey {
        version,
        secret,
        code,
        ..
    } = own;
    let halves = AccountKeys::of(secret)?.halves();
    let mut locks = vec![
        device_lock(entropy, account, *version, secret, device, Vec::new())?,
        recovery_lock(entropy, account, *version, secret, &code.sealing)?,
    ];
    if let Some(half) = nessa {
        locks.push(nessa_lock(entropy, account, *version, secret, half)?);
    }
    Ok(Draft {
        base: before.map(|before| before.revision),
        public_key: public_key(account, *version, &halves, code),
        server_access: ServerAccess::Off,
        earlier: Vec::new(),
        locks,
    })
}

pub fn with_device(
    entropy: &dyn Entropy,
    record: &AccountKey,
    secret: &AccountSecret,
    card: &DeviceCard,
    introductions: Vec<DeviceIntroduction>,
) -> Result<Draft, SealingProblem> {
    let mut draft = Draft::of(record);
    draft.locks.retain(|lock| {
        !matches!(&lock.holder, AccountKeyHolder::Device { device, .. } if *device == card.device)
    });
    draft.locks.push(device_lock(
        entropy,
        &record.public_key.account,
        record.public_key.version,
        secret,
        card,
        introductions,
    )?);
    Ok(draft)
}

type Approve<'a> = dyn Fn(&[u8]) -> Result<Option<[u8; 64]>, SealingProblem> + 'a;

pub struct Replacing<'a> {
    pub account: &'a str,
    pub follows: &'a OwnKey,
    pub newest: Seen,
    pub server_access: ServerAccess,
    pub nessa: Option<[u8; 32]>,
    pub next: &'a AccountSecret,
    pub code: CodeHalves,
    pub devices: &'a [(DeviceCard, Vec<DeviceIntroduction>)],
    pub approve: &'a Approve<'a>,
}

pub fn next_version(
    entropy: &dyn Entropy,
    replacing: &Replacing<'_>,
) -> Result<Draft, SealingProblem> {
    let Replacing {
        account,
        follows,
        newest,
        server_access,
        nessa,
        next,
        code,
        devices,
        approve,
    } = replacing;
    let version = newest
        .version
        .checked_add(1)
        .ok_or(SealingProblem::Malformed)?;
    let after = AccountKeys::of(next)?.halves();
    let mut key = public_key(account, version, &after, code);
    key.follows = Some(FollowedKey {
        version: follows.version,
        continues: String::new(),
        approved: None,
    });
    let statement = next_account_key_statement(&key)?;
    key.follows = Some(FollowedKey {
        version: follows.version,
        continues: to_text(&AccountKeys::of(&follows.secret)?.sign(&statement)),
        approved: approve(&statement)?.map(|signature| to_text(&signature)),
    });
    let earlier = lock_earlier(entropy, account, version, next, follows, &[])?;
    let mut locks = Vec::with_capacity(devices.len() + 2);
    for (card, introductions) in *devices {
        let introductions = introductions.clone();
        locks.push(device_lock(
            entropy,
            account,
            version,
            next,
            card,
            introductions,
        )?);
    }
    locks.push(recovery_lock(
        entropy,
        account,
        version,
        next,
        &code.sealing,
    )?);
    if let Some(half) = nessa {
        locks.push(nessa_lock(entropy, account, version, next, half)?);
    }
    Ok(Draft {
        base: Some(newest.revision),
        public_key: key,
        server_access: *server_access,
        earlier,
        locks,
    })
}

pub fn staying(
    record: &AccountKey,
    left_out: &[String],
    mine: &DeviceCard,
) -> Result<Vec<(DeviceCard, Vec<DeviceIntroduction>)>, SealingProblem> {
    let mut stay = Vec::with_capacity(record.locks.len() + 1);
    if !left_out.contains(&mine.device) {
        stay.push((mine.clone(), Vec::new()));
    }
    for lock in &record.locks {
        if let AccountKeyHolder::Device {
            device,
            sealing,
            signing,
            introductions,
        } = &lock.holder
        {
            if *device != mine.device && !left_out.contains(device) {
                let card = DeviceCard {
                    device: device.clone(),
                    sealing: from_text_32(sealing)?,
                    signing: from_text_32(signing)?,
                };
                stay.push((card, introductions.clone()));
            }
        }
    }
    Ok(stay)
}

pub fn earlier_secret(
    record: &AccountKey,
    secret: &AccountSecret,
    version: u32,
) -> Result<AccountSecret, SealingProblem> {
    if version == record.public_key.version {
        return Ok(secret.clone());
    }
    let earlier = record
        .earlier
        .iter()
        .find(|one| one.version == version)
        .ok_or(SealingProblem::CannotOpen)?;
    open_account_secret(
        AccountKeys::of(secret)?.sealing_secret(),
        AccountSecretLock {
            account: &record.public_key.account,
            version,
            holder: AccountSecretFor::Newest(record.public_key.version),
        },
        &earlier.locked,
    )
}

pub fn same_key(record: &AccountKey, halves: &Halves) -> Result<bool, SealingProblem> {
    let statement = account_key_statement(
        &record.public_key,
        record.revision,
        record.server_access,
        &record.earlier,
        &record.locks,
    )?;
    Ok(halves_of(&record.public_key)? == *halves
        && signed_by(&halves.signing, &statement, &from_text(&record.signature)?))
}

pub fn own_secret(
    record: &AccountKey,
    device: &str,
    sealing: &SealingSecret,
) -> Result<Option<AccountSecret>, SealingProblem> {
    let mine = to_text(&public_half(sealing)?);
    let Some(lock) = record.locks.iter().find(|lock| {
        matches!(&lock.holder, AccountKeyHolder::Device { device: one, sealing, .. }
            if one == device && *sealing == mine)
    }) else {
        return Ok(None);
    };
    let secret = open_account_secret(
        sealing,
        AccountSecretLock {
            account: &record.public_key.account,
            version: record.public_key.version,
            holder: AccountSecretFor::Device(device),
        },
        &lock.locked,
    )?;
    if AccountKeys::of(&secret)?.halves() != halves_of(&record.public_key)? {
        return Err(SealingProblem::CannotOpen);
    }
    Ok(Some(secret))
}

pub fn device_of(lock: &AccountKeyLock) -> Option<&str> {
    match &lock.holder {
        AccountKeyHolder::Device { device, .. } => Some(device),
        _ => None,
    }
}

pub fn devices_of(record: &AccountKey) -> impl Iterator<Item = &str> {
    record.locks.iter().filter_map(device_of)
}

#[must_use]
pub fn names_each_device_once(record: &AccountKey) -> bool {
    let mut seen = BTreeSet::new();
    devices_of(record).all(|device| seen.insert(device))
}
