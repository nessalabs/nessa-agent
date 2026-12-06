use std::{
    io::{Read, Write},
    path::Path,
};

use nessa_local_storage::{open, OpenMode, PrivateTempFile};
use ring::aead::NONCE_LEN;
use zeroize::Zeroizing;

use crate::{
    application::{DataKey, KeyWrap, WrapContext, WrapError, DATA_KEY_BYTES},
    domain::ScopeClass,
};

const WRAP_VERSION: &[u8] = b"nessa-key-wrap/v1";

pub struct FileKeyWrap {
    class: ScopeClass,
    principal: String,
    key: DataKey,
}

fn unavailable(error: std::io::Error) -> WrapError {
    WrapError::Unavailable(error.to_string())
}

fn stored(path: &Path) -> std::io::Result<Zeroizing<Vec<u8>>> {
    let mut file = open(path, OpenMode::ReadNonblocking)?;
    let mut bytes = Zeroizing::new(Vec::new());
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl FileKeyWrap {
    pub fn open(directory: &Path, class: ScopeClass, principal: &str) -> Result<Self, WrapError> {
        nessa_local_storage::create_directory(directory).map_err(unavailable)?;
        let path = directory.join(format!("{}.key", class.as_str()));
        let bytes = match stored(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let made = DataKey::generate()?;
                let mut file = PrivateTempFile::new_in(directory).map_err(unavailable)?;
                file.as_file_mut()
                    .write_all(made.expose())
                    .map_err(unavailable)?;
                file.as_file().sync_all().map_err(unavailable)?;
                match file.publish(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(unavailable(error)),
                }
                stored(&path).map_err(unavailable)?
            }
            Err(error) => return Err(unavailable(error)),
        };
        Ok(Self {
            class,
            principal: principal.to_owned(),
            key: DataKey::from_bytes(&bytes)
                .map_err(|_| WrapError::Damaged(format!("{} is not a key", path.display())))?,
        })
    }
}

fn address(wrap: &dyn KeyWrap, context: &WrapContext<'_>) -> Vec<u8> {
    crate::application::bound(&[
        WRAP_VERSION,
        wrap.class().as_str().as_bytes(),
        wrap.principal().as_bytes(),
        context.scope.as_str().as_bytes(),
        context.subject.as_bytes(),
    ])
}

pub(super) fn wrap_with(
    wrap: &dyn KeyWrap,
    master: &DataKey,
    context: &WrapContext<'_>,
    key: &DataKey,
) -> Result<Vec<u8>, WrapError> {
    crate::application::admit(wrap, context)?;
    let (mut wrapped, text) =
        crate::application::encrypt(master, &address(wrap, context), key.expose())?;
    wrapped.extend_from_slice(&text);
    Ok(wrapped)
}

pub(super) fn unwrap_with(
    wrap: &dyn KeyWrap,
    master: &DataKey,
    context: &WrapContext<'_>,
    wrapped: &[u8],
) -> Result<DataKey, WrapError> {
    crate::application::admit(wrap, context)?;
    if wrapped.len() < NONCE_LEN + DATA_KEY_BYTES {
        return Err(WrapError::Damaged("a wrapped key that is too short".into()));
    }
    let (nonce, text) = wrapped.split_at(NONCE_LEN);
    let key = crate::application::decrypt(master, &address(wrap, context), nonce, text)
        .map_err(|_| WrapError::Damaged("the key was wrapped for another address".into()))?;
    DataKey::from_bytes(&key)
}

impl KeyWrap for FileKeyWrap {
    fn class(&self) -> ScopeClass {
        self.class
    }

    fn principal(&self) -> &str {
        &self.principal
    }

    fn wrap(&self, context: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError> {
        wrap_with(self, &self.key, context, key)
    }

    fn unwrap(&self, context: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError> {
        unwrap_with(self, &self.key, context, wrapped)
    }
}
