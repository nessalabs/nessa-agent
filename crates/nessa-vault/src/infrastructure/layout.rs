use crate::{
    contract,
    domain::{Failure, RecoveryLock, RecoveryPublicKey},
};

/// The password's key encrypts the entries. Only a long password makes one.
const PASSWORD_ONLY: &[u8] = b"NESSAVAULT01";
/// A data key encrypts the entries, wrapped once for the password and once for
/// the recovery code.
const TWO_LOCKS: &[u8] = b"NESSAVAULT02";
pub(super) const SALT: usize = 16;
pub(super) const NONCE: usize = 24;
pub(super) const TAG: usize = 16;
pub(super) const WRAPPED: usize = 32 + TAG;
pub(super) const SEALED: usize = 32 + nessa_hpke::OVERHEAD;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct PasswordLock {
    /// The computer key this lock also needs.
    pub(super) device: Option<[u8; 16]>,
    pub(super) salt: [u8; SALT],
    pub(super) nonce: [u8; NONCE],
    pub(super) wrapped: [u8; WRAPPED],
}
impl PasswordLock {
    /// Everything a wrapped data key is bound to.
    pub(super) fn bound(device: Option<&[u8; 16]>, salt: &[u8; SALT]) -> Vec<u8> {
        let mut bound = TWO_LOCKS.to_vec();
        bound.push(u8::from(device.is_some()));
        bound.extend_from_slice(device.unwrap_or(&[0; 16]));
        bound.extend_from_slice(salt);
        bound
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Locks {
    pub(super) password: PasswordLock,
    pub(super) recovery: RecoveryLock,
    pub(super) sealed: [u8; SEALED],
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Header {
    PasswordOnly { salt: [u8; SALT] },
    TwoLocks(Box<Locks>),
}
impl Header {
    pub(super) fn recovery(&self) -> Option<RecoveryLock> {
        match self {
            Self::PasswordOnly { .. } => None,
            Self::TwoLocks(locks) => Some(locks.recovery),
        }
    }
    pub(super) fn encode(&self) -> Vec<u8> {
        match self {
            Self::PasswordOnly { salt } => [PASSWORD_ONLY, salt].concat(),
            Self::TwoLocks(locks) => {
                let password = &locks.password;
                let mut bytes = PasswordLock::bound(password.device.as_ref(), &password.salt);
                bytes.extend_from_slice(&password.nonce);
                bytes.extend_from_slice(&password.wrapped);
                bytes.extend_from_slice(&locks.recovery.public_key.0);
                bytes.extend_from_slice(&locks.sealed);
                bytes.push(u8::from(locks.recovery.account_needs_locking));
                bytes.extend_from_slice(&locks.recovery.set_at_unix_ms.to_be_bytes());
                bytes
            }
        }
    }
    /// Bytes the recovery lock's sealed data key is bound to.
    pub(super) fn recovery_bound(public_key: &RecoveryPublicKey) -> Vec<u8> {
        [TWO_LOCKS, &public_key.0].concat()
    }
}

/// A vault file, split but not verified.
pub(super) struct Parsed<'a> {
    pub(super) header: Header,
    /// The header's bytes, which the entries are bound to.
    pub(super) bound: &'a [u8],
    pub(super) nonce: [u8; NONCE],
    pub(super) entries: &'a [u8],
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Failure> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(Failure::Unavailable)?;
        self.0 = rest;
        Ok(*taken)
    }
    fn flag(&mut self) -> Result<bool, Failure> {
        match self.take::<1>()? {
            [0] => Ok(false),
            [1] => Ok(true),
            _ => Err(Failure::Unavailable),
        }
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Parsed<'_>, Failure> {
    if bytes.len() > contract::MAXIMUM_FILE_BYTES {
        return Err(Failure::Unavailable);
    }
    let mut reader = Reader(bytes);
    let layout = reader.take::<{ PASSWORD_ONLY.len() }>()?;
    let header = if layout == PASSWORD_ONLY {
        Header::PasswordOnly {
            salt: reader.take()?,
        }
    } else if layout == TWO_LOCKS {
        let needs_device = reader.flag()?;
        let device = reader.take()?;
        if !needs_device && device != [0; 16] {
            return Err(Failure::Unavailable);
        }
        let password = PasswordLock {
            device: needs_device.then_some(device),
            salt: reader.take()?,
            nonce: reader.take()?,
            wrapped: reader.take()?,
        };
        let public_key = RecoveryPublicKey(reader.take()?);
        let sealed = reader.take()?;
        Header::TwoLocks(Box::new(Locks {
            password,
            sealed,
            recovery: RecoveryLock {
                public_key,
                account_needs_locking: reader.flag()?,
                set_at_unix_ms: u64::from_be_bytes(reader.take()?),
            },
        }))
    } else {
        return Err(Failure::Unavailable);
    };
    let bound = &bytes[..bytes.len() - reader.0.len()];
    let nonce = reader.take()?;
    if reader.0.len() < TAG {
        return Err(Failure::Unavailable);
    }
    Ok(Parsed {
        header,
        bound,
        nonce,
        entries: reader.0,
    })
}
