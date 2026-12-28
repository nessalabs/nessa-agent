use nessa_account_key_core::Step;
use nessa_cloud_contract::{AccountKey, AccountKeyHolder, AccountPublicKey};
use nessa_cloud_sealing::{
    from_text, from_text_32, next_account_key_statement, signed_by, AccountKeys, AccountSecret,
    Halves, SealingProblem,
};

use super::earlier_secret;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeHalves {
    pub sealing: [u8; 32],
    pub approver: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownKey {
    pub version: u32,
    pub halves: Halves,
    pub approver: Option<[u8; 32]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    pub code: CodeHalves,
    pub earlier: Vec<u32>,
}

#[derive(Clone, Debug)]
pub enum EarlierSecretHere {
    Open(AccountSecret),
    Unread,
    Lost,
}

#[derive(Clone, Debug)]
pub struct EarlierKey {
    pub version: u32,
    pub secret: EarlierSecretHere,
}

#[derive(Clone, Debug)]
pub struct OwnKey {
    pub version: u32,
    pub secret: AccountSecret,
    pub code: CodeHalves,
    pub earlier: Vec<EarlierKey>,
}

impl KnownKey {
    pub fn read(key: &AccountPublicKey) -> Result<Self, SealingProblem> {
        Ok(Self {
            version: key.version,
            halves: halves_of(key)?,
            approver: key.approver.as_deref().map(from_text_32).transpose()?,
        })
    }

    pub fn step_to(&self, next: &AccountPublicKey) -> Result<Step, SealingProblem> {
        let mut step = Step {
            version: next.version,
            follows: next.follows.as_ref().map(|one| one.version),
            continues: false,
            approved: false,
        };
        let Some(follows) = &next.follows else {
            return Ok(step);
        };
        let statement = next_account_key_statement(next)?;
        step.continues = follows.version == self.version
            && signed_by(
                &self.halves.signing,
                &statement,
                &from_text(&follows.continues)?,
            );
        if let (Some(approver), Some(approved)) = (&self.approver, &follows.approved) {
            step.approved = signed_by(approver, &statement, &from_text(approved)?);
        }
        Ok(step)
    }
}

impl Behind {
    pub fn read(record: &AccountKey) -> Result<Self, SealingProblem> {
        let code = code_of(record)?.ok_or(SealingProblem::Malformed)?;
        Ok(Self {
            code,
            earlier: record.earlier.iter().map(|one| one.version).collect(),
        })
    }
}

impl OwnKey {
    pub fn opened(
        record: &AccountKey,
        secret: AccountSecret,
        known: &[&Self],
    ) -> Result<Self, SealingProblem> {
        let Behind { code, earlier } = Behind::read(record)?;
        let of = |version| {
            let mut open = known.iter().filter_map(|one| one.secret_of(version));
            if let Some(secret) = open.next() {
                EarlierSecretHere::Open(secret.clone())
            } else if known.iter().any(|one| one.has_lost(version)) {
                EarlierSecretHere::Lost
            } else {
                EarlierSecretHere::Unread
            }
        };
        let earlier = earlier
            .into_iter()
            .map(|version| EarlierKey {
                version,
                secret: of(version),
            })
            .collect();
        Ok(Self {
            version: record.public_key.version,
            secret,
            code,
            earlier,
        })
    }

    #[must_use]
    pub fn secret_of(&self, version: u32) -> Option<&AccountSecret> {
        if version == self.version {
            return Some(&self.secret);
        }
        let mut earlier = self.earlier.iter();
        match &earlier.find(|one| one.version == version)?.secret {
            EarlierSecretHere::Open(secret) => Some(secret),
            EarlierSecretHere::Unread | EarlierSecretHere::Lost => None,
        }
    }

    #[must_use]
    pub fn is_the_key_with(&self, version: u32, secret: &AccountSecret) -> bool {
        self.version == version && self.secret.expose() == secret.expose()
    }

    #[must_use]
    pub fn has_lost(&self, version: u32) -> bool {
        self.earlier
            .iter()
            .any(|one| one.version == version && matches!(one.secret, EarlierSecretHere::Lost))
    }

    pub fn unread(&self) -> impl Iterator<Item = u32> + '_ {
        let unread = |one: &&EarlierKey| matches!(one.secret, EarlierSecretHere::Unread);
        self.earlier.iter().filter(unread).map(|one| one.version)
    }

    pub fn reads(
        &mut self,
        record: &AccountKey,
        key: &AccountPublicKey,
    ) -> Result<(), SealingProblem> {
        let secret = earlier_secret(record, &self.secret, key.version)?;
        if AccountKeys::of(&secret)?.halves() != halves_of(key)? {
            return Err(SealingProblem::CannotOpen);
        }
        let mut earlier = self.earlier.iter_mut();
        if let Some(one) = earlier.find(|one| one.version == key.version) {
            one.secret = EarlierSecretHere::Open(secret);
        }
        Ok(())
    }

    #[must_use]
    pub fn alone(&self) -> Self {
        let mut alone = self.clone();
        for one in &mut alone.earlier {
            if matches!(one.secret, EarlierSecretHere::Unread) {
                one.secret = EarlierSecretHere::Lost;
            }
        }
        alone
    }

    #[must_use]
    pub fn goes_on_to(&self, secret: AccountSecret, version: u32, code: CodeHalves) -> Self {
        let mut earlier = self.earlier.clone();
        earlier.push(EarlierKey {
            version: self.version,
            secret: EarlierSecretHere::Open(self.secret.clone()),
        });
        Self {
            version,
            secret,
            code,
            earlier,
        }
    }

    #[must_use]
    pub fn behind(&self) -> Behind {
        Behind {
            code: self.code,
            earlier: self.earlier.iter().map(|one| one.version).collect(),
        }
    }

    pub fn known(&self) -> Result<KnownKey, SealingProblem> {
        Ok(KnownKey {
            version: self.version,
            halves: AccountKeys::of(&self.secret)?.halves(),
            approver: Some(self.code.approver),
        })
    }
}

pub fn halves_of(key: &AccountPublicKey) -> Result<Halves, SealingProblem> {
    Ok(Halves {
        sealing: from_text_32(&key.sealing)?,
        signing: from_text_32(&key.signing)?,
    })
}

pub fn code_of(record: &AccountKey) -> Result<Option<CodeHalves>, SealingProblem> {
    let mut locks = record.locks.iter();
    let lock = locks.find_map(|lock| match &lock.holder {
        AccountKeyHolder::Recovery { sealing } => Some(sealing),
        _ => None,
    });
    match (lock, &record.public_key.approver) {
        (Some(sealing), Some(approver)) => Ok(Some(CodeHalves {
            sealing: from_text_32(sealing)?,
            approver: from_text_32(approver)?,
        })),
        (None, None) => Ok(None),
        _ => Err(SealingProblem::Malformed),
    }
}

#[must_use]
pub fn still_approved<Key: Clone>(last_approved: &Key, next_is_approved: bool) -> Option<Key> {
    (!next_is_approved).then(|| last_approved.clone())
}
