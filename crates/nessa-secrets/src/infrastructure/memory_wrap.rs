use crate::{
    application::{DataKey, KeyWrap, WrapContext, WrapError},
    domain::ScopeClass,
};

use super::file_wrap::{unwrap_with, wrap_with};

pub struct MemoryKeyWrap {
    class: ScopeClass,
    principal: String,
    key: DataKey,
}

impl MemoryKeyWrap {
    pub fn generate(class: ScopeClass, principal: &str) -> Result<Self, WrapError> {
        Ok(Self {
            class,
            principal: principal.to_owned(),
            key: DataKey::generate()?,
        })
    }
}

impl KeyWrap for MemoryKeyWrap {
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
