use crate::{
    application::{DataKey, KeyWrap, WrapContext, WrapError},
    domain::ScopeClass,
};

use super::file_wrap::{unwrap_with, wrap_with};

pub struct MemoryKeyWrap {
    class: ScopeClass,
    key: DataKey,
}

impl MemoryKeyWrap {
    pub fn generate(class: ScopeClass) -> Result<Self, WrapError> {
        Ok(Self {
            class,
            key: DataKey::generate()?,
        })
    }
}

impl KeyWrap for MemoryKeyWrap {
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
