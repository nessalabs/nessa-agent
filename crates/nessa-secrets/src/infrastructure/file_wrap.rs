use std::{
    io::{self, Read, Write},
    path::Path,
};

use nessa_local_storage::{open, OpenMode, PrivateTempFile};
use ring::aead::NONCE_LEN;
use zeroize::Zeroizing;

use crate::{
    application::{decrypt, encrypt, DataKey, KeyWrap, WrapContext, WrapError, DATA_KEY_BYTES},
    domain::ScopeClass,
};

const WRAP_VERSION: &[u8] = b"nessa-key-wrap/v1";

pub struct FileKeyWrap {
    class: ScopeClass,
    key: DataKey,
}

fn unavailable(error: io::Error) -> WrapError {
    WrapError::Unavailable(error.to_string())
}

fn stored(path: &Path) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut file = open(path, OpenMode::ReadNonblocking)?;
    let mut bytes = Zeroizing::new(Vec::new());
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl FileKeyWrap {
    pub fn open(directory: &Path, class: ScopeClass) -> Result<Self, WrapError> {
        nessa_local_storage::create_directory(directory).map_err(unavailable)?;
        let path = directory.join(format!("{}.key", class.as_str()));
        let bytes = match stored(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let made = DataKey::generate()?;
                let mut file = PrivateTempFile::new_in(directory).map_err(unavailable)?;
                file.as_file_mut()
                    .write_all(made.expose())
                    .map_err(unavailable)?;
                file.as_file().sync_all().map_err(unavailable)?;
                match file.publish(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(unavailable(error)),
                }
                nessa_local_storage::sync_directory(directory).map_err(unavailable)?;
                stored(&path).map_err(unavailable)?
            }
            Err(error) => return Err(unavailable(error)),
        };
        Ok(Self {
            class,
            key: DataKey::from_bytes(&bytes)
                .map_err(|_| WrapError::Damaged(format!("{} is not a key", path.display())))?,
        })
    }
}

fn address(context: &WrapContext<'_>) -> Vec<u8> {
    [WRAP_VERSION, context.bound().as_slice()].concat()
}

pub(super) fn wrap_with(
    class: ScopeClass,
    master: &DataKey,
    context: &WrapContext<'_>,
    key: &DataKey,
) -> Result<Vec<u8>, WrapError> {
    context.admitted_by(class)?;
    let (mut wrapped, text) = encrypt(master, &address(context), key.expose())?;
    wrapped.extend_from_slice(&text);
    Ok(wrapped)
}

pub(super) fn unwrap_with(
    class: ScopeClass,
    master: &DataKey,
    context: &WrapContext<'_>,
    wrapped: &[u8],
) -> Result<DataKey, WrapError> {
    context.admitted_by(class)?;
    if wrapped.len() < NONCE_LEN + DATA_KEY_BYTES {
        return Err(WrapError::Damaged("a wrapped key that is too short".into()));
    }
    let (nonce, text) = wrapped.split_at(NONCE_LEN);
    DataKey::from_bytes(&decrypt(master, &address(context), nonce, text)?)
}

impl KeyWrap for FileKeyWrap {
    fn class(&self) -> ScopeClass {
        self.class
    }

    fn wrap(&self, context: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError> {
        wrap_with(self.class, &self.key, context, key)
    }

    fn unwrap(&self, context: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError> {
        unwrap_with(self.class, &self.key, context, wrapped)
    }
}
