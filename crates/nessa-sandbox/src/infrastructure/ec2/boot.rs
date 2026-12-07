use std::collections::BTreeMap;

use super::query::UserData;
use crate::{application::SandboxError, infrastructure::boot_environment};

pub const MAX_USER_DATA_BYTES: usize = 16 * 1024;

pub fn user_data(environment: BTreeMap<String, String>) -> Result<UserData, SandboxError> {
    boot_environment::text(environment, MAX_USER_DATA_BYTES, "EC2 user data").map(UserData::new)
}

pub use boot_environment::environment;
