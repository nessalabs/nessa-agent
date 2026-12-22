use super::{
    device_key::{load_or_make, named, NoDeviceKeys},
    file_tries::{changed, FileTries},
    layout::{parse, Header, Locks, Parsed, PasswordLock, NONCE, SALT, WRAPPED},
    recovery_key::RecoveryKey,
};
use crate::{
    application::{DeviceKeyStore, Entropy, ObservationClock, Repository, Tries, TriesChange},
    contract,
    domain::{
        ChangePublication, DeviceKey, EntryName, Failure, Passphrase, RecoveryChange, RecoveryCode,
        RecoveryLock, RecoveryPublicKey, RecoveryPublication, Secret, VaultKey,
    },
};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use nessa_local_storage::{create_directory, open, OpenMode, PrivateTempFile};
use nessa_vault_core::protection::Protection;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;
const RECOVERY_USE: &[u8] = b"nessa vault recovery lock v1";
type Entries = BTreeMap<EntryName, Secret>;
/// Native entropy, supplied at composition rather than selected by application code.
pub struct OsEntropy;
impl Entropy for OsEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failure> {
        getrandom::fill(bytes).map_err(|_| Failure::Unavailable)
    }
}
/// Atomic ciphertext-file effects, separated so publication failures can be
/// tested before and after replacement without touching any real user vault.
/// The adapter reports IO facts; the repository owns publication classification.
pub trait FilePublication: Send + Sync {
    fn prepare(&self, directory: &Path, bytes: &[u8]) -> Result<PrivateTempFile, Failure>;
    fn replace(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure>;
    fn publish_new(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure>;
    fn sync(&self, directory: &Path) -> Result<(), Failure>;
}
/// The existing private-file publication and platform durability implementation.
pub struct NativeFilePublication;
impl FilePublication for NativeFilePublication {
    fn prepare(&self, directory: &Path, bytes: &[u8]) -> Result<PrivateTempFile, Failure> {
        let mut temporary = PrivateTempFile::new_in(directory).map_err(io)?;
        temporary.as_file_mut().write_all(bytes).map_err(io)?;
        temporary.as_file().sync_all().map_err(io)?;
        Ok(temporary)
    }
    fn replace(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure> {
        temporary.persist(destination).map_err(io)
    }
    fn publish_new(&self, temporary: PrivateTempFile, destination: &Path) -> Result<(), Failure> {
        temporary.publish(destination).map_err(io)
    }
    fn sync(&self, directory: &Path) -> Result<(), Failure> {
        nessa_local_storage::sync_directory(directory).map_err(io)
    }
}
/// One bounded encrypted file. All mutations reload durable truth under a shared
/// private lock before atomic replacement, so competing processes cannot lose updates.
pub struct EncryptedFileVault {
    directory: PathBuf,
    entropy: Arc<dyn Entropy>,
    publication: Arc<dyn FilePublication>,
    device_keys: Arc<dyn DeviceKeyStore>,
    /// Stamps when a recovery lock was set. Without one, none can be set.
    clock: Option<Arc<dyn ObservationClock>>,
    /// The count for a vault whose password opens it alone.
    tries: Mutex<Tries>,
}
impl EncryptedFileVault {
    /// A vault for a computer without a key store, opened by a long password only.
    pub fn new(directory: PathBuf, entropy: Arc<dyn Entropy>) -> Self {
        Self::with_publication(directory, entropy, Arc::new(NativeFilePublication))
    }
    /// Allow a recovery code and, where `device_keys` answers, a short password.
    pub fn with_recovery(
        mut self,
        device_keys: Arc<dyn DeviceKeyStore>,
        clock: Arc<dyn ObservationClock>,
    ) -> Self {
        self.device_keys = device_keys;
        self.clock = Some(clock);
        self
    }
    /// Inject ciphertext publication effects, preserving the same repository rules.
    pub fn with_publication(
        directory: PathBuf,
        entropy: Arc<dyn Entropy>,
        publication: Arc<dyn FilePublication>,
    ) -> Self {
        Self {
            directory,
            entropy,
            publication,
            device_keys: Arc::new(NoDeviceKeys),
            clock: None,
            tries: Mutex::new(Tries {
                wrong: 0,
                cleared: 0,
            }),
        }
    }
    fn path(&self) -> PathBuf {
        self.directory.join("entries.enc")
    }
    fn lock(&self) -> Result<File, Failure> {
        self.lock_named("entries.lock")
    }
    fn lock_named(&self, name: &str) -> Result<File, Failure> {
        create_directory(&self.directory).map_err(io)?;
        let file = open(&self.directory.join(name), OpenMode::OpenOrCreate).map_err(io)?;
        file.lock().map_err(io)?;
        Ok(file)
    }
    fn load(&self) -> Result<Option<Vec<u8>>, Failure> {
        let mut file = match open(&self.path(), OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Failure::Unavailable),
        };
        Self::read_bytes(&mut file).map(Some)
    }
    fn read_bytes(file: &mut File) -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        Read::by_ref(file)
            .take((contract::MAXIMUM_FILE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        parse(&bytes)?;
        Ok(bytes)
    }
    fn required(&self) -> Result<Vec<u8>, Failure> {
        self.load()?.ok_or(Failure::Unavailable)
    }
    fn random<const N: usize>(&self) -> Result<Zeroizing<[u8; N]>, Failure> {
        let mut bytes = Zeroizing::new([0; N]);
        self.entropy.fill(bytes.as_mut())?;
        Ok(bytes)
    }
    fn derive(
        passphrase: &Passphrase,
        salt: &[u8; SALT],
        device_key: Option<&[u8; 32]>,
    ) -> Result<Zeroizing<[u8; 32]>, Failure> {
        let params = Params::new(
            contract::KDF_MEMORY_KI_B as u32,
            contract::KDF_ITERATIONS as u32,
            contract::KDF_PARALLELISM as u32,
            Some(32),
        )
        .map_err(|_| Failure::Unavailable)?;
        // Argon2's allocating convenience method does not erase its block Vec.
        // Own the scratch allocation so it is erased on success, error and unwind.
        let mut memory = Zeroizing::new(vec![Block::default(); params.block_count()]);
        let mut key = Zeroizing::new([0; 32]);
        match device_key {
            Some(secret) => {
                Argon2::new_with_secret(secret, Algorithm::Argon2id, Version::V0x13, params)
                    .map_err(|_| Failure::Unavailable)?
            }
            None => Argon2::new(Algorithm::Argon2id, Version::V0x13, params),
        }
        .hash_password_into_with_memory(passphrase.bytes(), salt, &mut *key, &mut *memory)
        .map_err(|_| Failure::Unavailable)?;
        Ok(key)
    }
    fn decrypt(
        key: &[u8; 32],
        nonce: &[u8; NONCE],
        aad: &[u8],
        msg: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Failure> {
        XChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| Failure::Unavailable)?
            .decrypt(XNonce::from_slice(nonce), Payload { msg, aad })
            .map(Zeroizing::new)
            .map_err(|_| Failure::WrongPassphrase)
    }
    fn encrypt(
        key: &[u8; 32],
        nonce: &[u8; NONCE],
        aad: &[u8],
        msg: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        XChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| Failure::Unavailable)?
            .encrypt(XNonce::from_slice(nonce), Payload { msg, aad })
            .map_err(|_| Failure::Unavailable)
    }
    fn wrap(
        &self,
        wrapping: &[u8; 32],
        device: Option<[u8; 16]>,
        salt: [u8; SALT],
        data: &[u8; 32],
    ) -> Result<PasswordLock, Failure> {
        let nonce = *self.random::<NONCE>()?;
        let bound = PasswordLock::bound(device.as_ref(), &salt);
        let wrapped: [u8; WRAPPED] = Self::encrypt(wrapping, &nonce, &bound, data)?
            .try_into()
            .map_err(|_| Failure::Unavailable)?;
        Ok(PasswordLock {
            device,
            salt,
            nonce,
            wrapped,
        })
    }
    fn unwrap(lock: &PasswordLock, wrapping: &[u8; 32]) -> Result<Zeroizing<[u8; 32]>, Failure> {
        let bound = PasswordLock::bound(lock.device.as_ref(), &lock.salt);
        data_key(&Self::decrypt(
            wrapping,
            &lock.nonce,
            &bound,
            &lock.wrapped,
        )?)
    }
    /// Lock a new data key for the password and the recovery code.
    fn lock_with(
        &self,
        password: (&[u8; 32], Option<[u8; 16]>, [u8; SALT]),
        recovery: RecoveryLock,
    ) -> Result<(Header, VaultKey), Failure> {
        let (wrapping, device, salt) = password;
        let data = self.random::<32>()?;
        let sealed = nessa_hpke::seal(
            &*self.random::<32>()?,
            &recovery.public_key.0,
            RECOVERY_USE,
            &Header::recovery_bound(&recovery.public_key),
            data.as_ref(),
        )
        .map_err(|_| Failure::Unavailable)?
        .try_into()
        .map_err(|_| Failure::Unavailable)?;
        let locks = Locks {
            password: self.wrap(wrapping, device, salt, &data)?,
            recovery,
            sealed,
        };
        let key = VaultKey {
            data,
            password: Some(Zeroizing::new(*wrapping)),
        };
        Ok((Header::TwoLocks(Box::new(locks)), key))
    }
    /// A new password lock, with the computer's key when the password is short.
    /// Called under the vault's file lock.
    fn lock_password(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
        recovery: Option<RecoveryLock>,
    ) -> Result<(Header, VaultKey), Failure> {
        let device = match (passphrase.protection()?, &recovery) {
            (Protection::Alone, _) => None,
            (Protection::WithComputerKey, None) => return Err(Failure::RecoveryCodeNeeded),
            (Protection::WithComputerKey, Some(_)) => {
                Some(device.ok_or(Failure::DeviceKeyUnavailable)?)
            }
        };
        let salt = *self.random::<SALT>()?;
        let wrapping = Self::derive(passphrase, &salt, device.map(|device| &*device.key))?;
        match recovery {
            Some(recovery) => {
                self.lock_with((&wrapping, device.map(|device| device.id), salt), recovery)
            }
            None => Ok((
                Header::PasswordOnly { salt },
                VaultKey {
                    data: wrapping.clone(),
                    password: Some(wrapping),
                },
            )),
        }
    }
    fn recovery_lock(
        &self,
        public_key: RecoveryPublicKey,
        account_needs_locking: bool,
    ) -> Result<RecoveryLock, Failure> {
        let clock = self.clock.as_ref().ok_or(Failure::Unavailable)?;
        Ok(RecoveryLock {
            public_key,
            account_needs_locking,
            set_at_unix_ms: clock.unix_millis()?,
        })
    }
    fn entries(bytes: &[u8], key: &[u8; 32]) -> Result<Entries, Failure> {
        let file = parse(bytes)?;
        let plaintext = Self::decrypt(key, &file.nonce, file.bound, file.entries)?;
        let encoded: BTreeMap<String, SecretText> =
            serde_json::from_slice(&plaintext).map_err(|_| Failure::Unavailable)?;
        if encoded.len() > contract::MAXIMUM_ENTRIES {
            return Err(Failure::Unavailable);
        }
        let mut entries = BTreeMap::new();
        for (name, value) in encoded {
            let name = EntryName::new(name)?;
            let value = value.0;
            let bytes = Secret::new(
                STANDARD
                    .decode(value.as_bytes())
                    .map_err(|_| Failure::Unavailable)?,
            );
            if bytes.len() > contract::MAXIMUM_ENTRY_BYTES {
                return Err(Failure::Unavailable);
            }
            entries.insert(name, bytes);
        }
        Ok(entries)
    }
    fn seal(&self, header: &Header, entries: &Entries, key: &[u8; 32]) -> Result<Vec<u8>, Failure> {
        if entries.len() > contract::MAXIMUM_ENTRIES
            || entries
                .values()
                .any(|value| value.len() > contract::MAXIMUM_ENTRY_BYTES)
        {
            return Err(Failure::Capacity);
        }
        let encoded: BTreeMap<&str, Zeroizing<String>> = entries
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str(),
                    Zeroizing::new(STANDARD.encode(value.as_slice())),
                )
            })
            .collect();
        // Serialize references; every owned base64 value and plaintext buffer is zeroizing.
        let exposed: BTreeMap<&str, &str> = encoded
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let plaintext =
            Zeroizing::new(serde_json::to_vec(&exposed).map_err(|_| Failure::Unavailable)?);
        let mut bytes = header.encode();
        let nonce = *self.random::<NONCE>()?;
        let ciphertext = Self::encrypt(key, &nonce, &bytes, &plaintext)?;
        bytes.extend_from_slice(&nonce);
        bytes.extend_from_slice(&ciphertext);
        if bytes.len() > contract::MAXIMUM_FILE_BYTES {
            return Err(Failure::Capacity);
        }
        Ok(bytes)
    }
    fn persist(&self, bytes: &[u8], new: bool) -> Result<(), Failure> {
        let temporary = self.publication.prepare(&self.directory, bytes)?;
        if new {
            self.publication.publish_new(temporary, &self.path())?;
        } else {
            self.publication.replace(temporary, &self.path())?;
        }
        self.publication.sync(&self.directory)?;
        if self.required()? != bytes {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
    /// The same entries under a new header and data key, read back and compared
    /// before anything is replaced. O(n) in the file.
    fn prepared(
        &self,
        entries: &Entries,
        header: &Header,
        key: &VaultKey,
    ) -> Result<(PrivateTempFile, Vec<u8>), Failure> {
        let bytes = self.seal(header, entries, &key.data)?;
        let mut temporary = self.publication.prepare(&self.directory, &bytes)?;
        temporary
            .as_file_mut()
            .seek(SeekFrom::Start(0))
            .map_err(io)?;
        let prepared = Self::read_bytes(temporary.as_file_mut())?;
        if prepared != bytes {
            return Err(Failure::Unavailable);
        }
        let verified = Self::entries(&prepared, &key.data).map_err(|_| Failure::Unavailable)?;
        let same = verified.len() == entries.len()
            && verified.iter().zip(entries.iter()).all(
                |((actual_name, actual), (expected_name, expected))| {
                    actual_name == expected_name && actual.as_slice() == expected.as_slice()
                },
            );
        if !same || !Self::opens(&parse(&prepared)?, key)? {
            return Err(Failure::Unavailable);
        }
        Ok((temporary, bytes))
    }
    fn opens(file: &Parsed<'_>, key: &VaultKey) -> Result<bool, Failure> {
        let (Header::TwoLocks(locks), Some(wrapping)) = (&file.header, &key.password) else {
            return Ok(true);
        };
        Ok(Self::unwrap(&locks.password, wrapping)
            .map_err(|_| Failure::Unavailable)?
            .as_ref()
            == key.data.as_ref())
    }
    /// From this call onward, an IO failure cannot prove that the old file won.
    fn replace(&self, temporary: PrivateTempFile, bytes: &[u8]) -> Result<(), Failure> {
        self.publication.replace(temporary, &self.path())?;
        self.publication.sync(&self.directory)?;
        if self.required()? == bytes {
            Ok(())
        } else {
            Err(Failure::Unavailable)
        }
    }
    fn modify(
        &self,
        key: &VaultKey,
        name: &EntryName,
        value: Option<&[u8]>,
    ) -> Result<(), Failure> {
        let _lock = self.lock()?;
        let previous = self.required()?;
        let mut entries = Self::entries(&previous, &key.data).map_err(|_| Failure::Unavailable)?;
        match value {
            Some(value) => {
                entries.insert(name.clone(), Secret::new(value.to_vec()));
            }
            None => {
                if entries.remove(name).is_none() {
                    return Ok(());
                }
            }
        }
        let bytes = self.seal(&parse(&previous)?.header, &entries, &key.data)?;
        self.persist(&bytes, false)
    }
    fn saved_tries(&self) -> Result<Option<FileTries>, Failure> {
        let short = match self.load()? {
            Some(bytes) => matches!(
                parse(&bytes)?.header,
                Header::TwoLocks(locks) if locks.password.device.is_some()
            ),
            None => false,
        };
        Ok(short.then(|| self.file_tries()))
    }
    fn file_tries(&self) -> FileTries {
        FileTries {
            directory: self.directory.clone(),
            worst: contract::waits().worst(),
        }
    }
    /// A short password's count is saved before the vault that needs it, so a
    /// missing one was removed.
    fn start_count(&self, header: &Header) -> Result<(), Failure> {
        match header {
            Header::TwoLocks(locks) if locks.password.device.is_some() => {
                self.file_tries().change(TriesChange::Clear).map(|_| ())
            }
            _ => Ok(()),
        }
    }
}
fn data_key(bytes: &[u8]) -> Result<Zeroizing<[u8; 32]>, Failure> {
    let mut key = Zeroizing::new([0; 32]);
    if bytes.len() != key.len() {
        return Err(Failure::Unavailable);
    }
    key.copy_from_slice(bytes);
    Ok(key)
}
fn io(_: std::io::Error) -> Failure {
    Failure::Unavailable
}
impl Repository for EncryptedFileVault {
    fn configured(&self) -> Result<bool, Failure> {
        Ok(self.load()?.is_some())
    }
    fn key_to_open(&self) -> Result<Option<DeviceKey>, Failure> {
        let Some(bytes) = self.load()? else {
            return Ok(None);
        };
        match parse(&bytes)?.header {
            Header::TwoLocks(locks) => locks
                .password
                .device
                .map(|id| named(self.device_keys.as_ref(), &id))
                .transpose(),
            Header::PasswordOnly { .. } => Ok(None),
        }
    }
    fn key_to_lock(&self, passphrase: &Passphrase) -> Result<Option<DeviceKey>, Failure> {
        match passphrase.protection()? {
            Protection::Alone => Ok(None),
            Protection::WithComputerKey => {
                let _making = self.lock_named("device-key.lock")?;
                load_or_make(self.device_keys.as_ref(), self.entropy.as_ref()).map(Some)
            }
        }
    }
    fn create(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
        code: Option<&RecoveryCode>,
        initial: &[(EntryName, Secret)],
    ) -> Result<VaultKey, Failure> {
        passphrase.protection()?;
        let _lock = self.lock()?;
        if self.load()?.is_some() {
            return Err(Failure::AlreadyConfigured);
        }
        let entries: Entries = initial
            .iter()
            .map(|(name, bytes)| (name.clone(), bytes.clone()))
            .collect();
        if entries.len() != initial.len() {
            return Err(Failure::InvalidEntry);
        }
        let recovery = code
            .map(|code| self.recovery_lock(RecoveryKey::of(code)?.public_key, true))
            .transpose()?;
        let (header, key) = self.lock_password(passphrase, device, recovery)?;
        let sealed = self.seal(&header, &entries, &key.data)?;
        self.start_count(&header)?;
        self.persist(&sealed, true)?;
        Self::entries(&self.required()?, &key.data)?;
        Ok(key)
    }
    fn unlock(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> Result<VaultKey, Failure> {
        let _lock = self.lock()?;
        let bytes = self.required()?;
        match parse(&bytes)?.header {
            Header::PasswordOnly { salt } => {
                let data = Self::derive(passphrase, &salt, None)?;
                Self::entries(&bytes, &data)?;
                Ok(VaultKey {
                    password: passphrase.is_long().then(|| data.clone()),
                    data,
                })
            }
            Header::TwoLocks(locks) => {
                let device = locks
                    .password
                    .device
                    .map(|id| device.filter(|device| device.id == id).ok_or(Failure::Busy))
                    .transpose()?;
                let wrapping = Self::derive(
                    passphrase,
                    &locks.password.salt,
                    device.map(|device| &*device.key),
                )?;
                let data = Self::unwrap(&locks.password, &wrapping)?;
                Self::entries(&bytes, &data).map_err(|_| Failure::Unavailable)?;
                Ok(VaultKey {
                    data,
                    password: Some(wrapping),
                })
            }
        }
    }
    fn unlock_with_code(&self, code: &RecoveryCode) -> Result<VaultKey, Failure> {
        let _lock = self.lock()?;
        let bytes = self.required()?;
        let Header::TwoLocks(locks) = parse(&bytes)?.header else {
            return Err(Failure::WrongRecoveryCode);
        };
        let recovery = RecoveryKey::of(code)?;
        let data = recovery
            .open(
                RECOVERY_USE,
                &Header::recovery_bound(&recovery.public_key),
                &locks.sealed,
            )
            .ok_or(Failure::WrongRecoveryCode)?;
        let data = data_key(&data)?;
        Self::entries(&bytes, &data).map_err(|_| Failure::Unavailable)?;
        Ok(VaultKey {
            data,
            password: None,
        })
    }
    fn change_passphrase(
        &self,
        current_key: &VaultKey,
        new_passphrase: &Passphrase,
        device: Option<&DeviceKey>,
    ) -> ChangePublication {
        let prepare = || {
            new_passphrase.protection()?;
            let lock = self.lock()?;
            let previous = self.required()?;
            let entries =
                Self::entries(&previous, &current_key.data).map_err(|_| Failure::Unavailable)?;
            let recovery = parse(&previous)?.header.recovery();
            let (header, key) = self.lock_password(new_passphrase, device, recovery)?;
            let prepared = self.prepared(&entries, &header, &key)?;
            self.start_count(&header)?;
            Ok((lock, prepared))
        };
        match prepare() {
            Err(problem) => ChangePublication::Unchanged(problem),
            Ok((_lock, (temporary, bytes))) => match self.replace(temporary, &bytes) {
                Ok(()) => ChangePublication::Committed,
                Err(problem) => ChangePublication::Uncertain(problem),
            },
        }
    }
    fn make_code(&self) -> Result<RecoveryCode, Failure> {
        Ok(RecoveryCode::from_random(self.random()?))
    }
    fn change_recovery(&self, key: &VaultKey, change: RecoveryChange<'_>) -> RecoveryPublication {
        let prepare = || {
            let wrapping = key.password.as_ref().ok_or(Failure::PasswordChangeNeeded)?;
            let lock = self.lock()?;
            let previous = self.required()?;
            let entries = Self::entries(&previous, &key.data).map_err(|_| Failure::Unavailable)?;
            let (device, salt, owed) = match parse(&previous)?.header {
                Header::PasswordOnly { salt } => (None, salt, false),
                Header::TwoLocks(locks) => (
                    locks.password.device,
                    locks.password.salt,
                    locks.recovery.account_needs_locking,
                ),
            };
            let recovery = match change {
                RecoveryChange::New(code) => {
                    self.recovery_lock(RecoveryKey::of(code)?.public_key, true)?
                }
                RecoveryChange::Shared(public_key) => self.recovery_lock(public_key, owed)?,
            };
            let (header, key) = self.lock_with((wrapping, device, salt), recovery)?;
            Ok((lock, self.prepared(&entries, &header, &key)?, key))
        };
        match prepare() {
            Err(problem) => RecoveryPublication::Unchanged(problem),
            Ok((_lock, (temporary, bytes), key)) => match self.replace(temporary, &bytes) {
                Ok(()) => RecoveryPublication::Committed(key),
                Err(_) => RecoveryPublication::Uncertain,
            },
        }
    }
    fn recovery_set_at(&self) -> Result<Option<u64>, Failure> {
        let Some(bytes) = self.load()? else {
            return Ok(None);
        };
        Ok(parse(&bytes)?
            .header
            .recovery()
            .map(|lock| lock.set_at_unix_ms))
    }
    fn recovery(&self, key: &VaultKey) -> Result<Option<RecoveryLock>, Failure> {
        let bytes = self.required()?;
        Self::entries(&bytes, &key.data).map_err(|_| Failure::Unavailable)?;
        Ok(parse(&bytes)?.header.recovery())
    }
    fn account_locked(
        &self,
        key: &VaultKey,
        public_key: &RecoveryPublicKey,
    ) -> Result<bool, Failure> {
        let _lock = self.lock()?;
        let previous = self.required()?;
        let entries = Self::entries(&previous, &key.data).map_err(|_| Failure::Unavailable)?;
        let Header::TwoLocks(mut locks) = parse(&previous)?.header else {
            return Ok(false);
        };
        if locks.recovery.public_key != *public_key {
            return Ok(false);
        }
        if locks.recovery.account_needs_locking {
            locks.recovery.account_needs_locking = false;
            let bytes = self.seal(&Header::TwoLocks(locks), &entries, &key.data)?;
            self.persist(&bytes, false)?;
        }
        Ok(true)
    }
    fn keeps_device_keys(&self) -> bool {
        self.clock.is_some() && self.device_keys.load().is_ok()
    }
    fn tries(&self) -> Result<Tries, Failure> {
        match self.saved_tries()? {
            Some(saved) => saved.read(),
            None => Ok(*self.tries.lock().map_err(|_| Failure::Unavailable)?),
        }
    }
    fn change_tries(&self, change: TriesChange) -> Result<Tries, Failure> {
        if let Some(saved) = self.saved_tries()? {
            return saved.change(change);
        }
        let mut tries = self.tries.lock().map_err(|_| Failure::Unavailable)?;
        *tries = changed(*tries, change);
        Ok(*tries)
    }
    fn read(&self, key: &VaultKey, name: &EntryName) -> Result<Option<Secret>, Failure> {
        let _lock = self.lock()?;
        Ok(Self::entries(&self.required()?, &key.data)
            .map_err(|_| Failure::Unavailable)?
            .remove(name))
    }
    fn write(&self, key: &VaultKey, name: &EntryName, value: &[u8]) -> Result<(), Failure> {
        if value.len() > contract::MAXIMUM_ENTRY_BYTES {
            return Err(Failure::Capacity);
        }
        self.modify(key, name, Some(value))
    }
    fn delete(&self, key: &VaultKey, name: &EntryName) -> Result<(), Failure> {
        self.modify(key, name, None)
    }
}

struct SecretText(Zeroizing<String>);
impl<'de> serde::Deserialize<'de> for SecretText {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(Zeroizing::new(
            <String as serde::Deserialize>::deserialize(deserializer)?,
        )))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/data_key.rs"]
mod data_key_tests;
