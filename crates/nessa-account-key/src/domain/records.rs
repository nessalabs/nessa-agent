use std::collections::BTreeSet;

use super::DeviceCard;
use nessa_cloud_contract::{
    AccountKey, AccountKeyHolder, AccountKeyLock, AccountPublicKey, DeviceIntroduction,
    EarlierSecret, SaveAccountKeyRequest, ServerAccess,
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

fn public_key(
    account: &str,
    version: u32,
    halves: &Halves,
    continues: Option<String>,
) -> AccountPublicKey {
    AccountPublicKey {
        account: account.to_owned(),
        version,
        sealing: to_text(&halves.sealing),
        signing: to_text(&halves.signing),
        continues,
    }
}

pub fn halves_of(key: &AccountPublicKey) -> Result<Halves, SealingProblem> {
    Ok(Halves {
        sealing: from_text_32(&key.sealing)?,
        signing: from_text_32(&key.signing)?,
    })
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
    secret: &AccountSecret,
    device: &DeviceCard,
    recovery: &[u8; 32],
) -> Result<Draft, SealingProblem> {
    let halves = AccountKeys::of(secret)?.halves();
    Ok(Draft {
        base: None,
        public_key: public_key(account, 1, &halves, None),
        server_access: ServerAccess::Off,
        earlier: Vec::new(),
        locks: vec![
            device_lock(entropy, account, 1, secret, device, Vec::new())?,
            recovery_lock(entropy, account, 1, secret, recovery)?,
        ],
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

pub fn with_recovery(
    entropy: &dyn Entropy,
    record: &AccountKey,
    secret: &AccountSecret,
    half: &[u8; 32],
) -> Result<Draft, SealingProblem> {
    let mut draft = Draft::of(record);
    draft
        .locks
        .retain(|lock| !matches!(lock.holder, AccountKeyHolder::Recovery { .. }));
    draft.locks.push(recovery_lock(
        entropy,
        &record.public_key.account,
        record.public_key.version,
        secret,
        half,
    )?);
    Ok(draft)
}

pub fn next_version(
    entropy: &dyn Entropy,
    record: &AccountKey,
    secret: &AccountSecret,
    next: &AccountSecret,
    left_out: &[String],
    server_access: ServerAccess,
) -> Result<Draft, SealingProblem> {
    let account = &record.public_key.account;
    let version = record
        .public_key
        .version
        .checked_add(1)
        .ok_or(SealingProblem::Malformed)?;
    let before = AccountKeys::of(secret)?;
    let after = AccountKeys::of(next)?.halves();
    let mut key = public_key(account, version, &after, None);
    key.continues = Some(to_text(&before.sign(&next_account_key_statement(&key)?)));
    let mut earlier = Vec::with_capacity(record.earlier.len() + 1);
    let lock_earlier = |old: u32, one: &AccountSecret| {
        Ok::<_, SealingProblem>(EarlierSecret {
            version: old,
            locked: lock_account_secret(
                entropy,
                one,
                AccountSecretLock {
                    account,
                    version: old,
                    holder: AccountSecretFor::Newest(version),
                },
                &after.sealing,
            )?,
        })
    };
    for one in &record.earlier {
        let opened = earlier_secret(record, secret, one.version)?;
        earlier.push(lock_earlier(one.version, &opened)?);
    }
    earlier.push(lock_earlier(record.public_key.version, secret)?);
    let mut locks = Vec::with_capacity(record.locks.len());
    for lock in &record.locks {
        match &lock.holder {
            AccountKeyHolder::Device { device, .. } if left_out.contains(device) => {}
            AccountKeyHolder::Device {
                device,
                sealing,
                signing,
                introductions,
            } => {
                let card = DeviceCard {
                    device: device.clone(),
                    sealing: from_text_32(sealing)?,
                    signing: from_text_32(signing)?,
                };
                let introductions = introductions.clone();
                locks.push(device_lock(
                    entropy,
                    account,
                    version,
                    next,
                    &card,
                    introductions,
                )?);
            }
            AccountKeyHolder::Recovery { sealing } => locks.push(recovery_lock(
                entropy,
                account,
                version,
                next,
                &from_text_32(sealing)?,
            )?),
            AccountKeyHolder::Password { .. } => {}
        }
    }
    Ok(Draft {
        base: Some(record.revision),
        public_key: key,
        server_access,
        earlier,
        locks,
    })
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

pub fn follows(before: &Halves, next: &AccountPublicKey) -> Result<bool, SealingProblem> {
    let Some(continues) = &next.continues else {
        return Ok(false);
    };
    Ok(signed_by(
        &before.signing,
        &next_account_key_statement(next)?,
        &from_text(continues)?,
    ))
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

pub fn recovery_half(record: &AccountKey) -> Result<Option<[u8; 32]>, SealingProblem> {
    record
        .locks
        .iter()
        .find_map(|lock| match &lock.holder {
            AccountKeyHolder::Recovery { sealing } => Some(from_text_32(sealing)),
            _ => None,
        })
        .transpose()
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
