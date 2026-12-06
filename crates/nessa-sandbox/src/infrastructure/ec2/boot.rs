use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::query::UserData;
use crate::application::SandboxError;

pub const MAX_USER_DATA_BYTES: usize = 16 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BootDocument {
    environment: BTreeMap<String, String>,
}

pub fn user_data(environment: BTreeMap<String, String>) -> Result<UserData, SandboxError> {
    let text = serde_json::to_string(&BootDocument { environment })
        .map_err(|error| SandboxError::InvalidSpec(format!("boot environment: {error}")))?;
    if text.len() > MAX_USER_DATA_BYTES {
        return Err(SandboxError::InvalidSpec(format!(
            "the boot environment is {} bytes; EC2 user data holds {MAX_USER_DATA_BYTES}",
            text.len()
        )));
    }
    Ok(UserData::new(text))
}

pub fn environment(user_data: &str) -> Option<BTreeMap<String, String>> {
    serde_json::from_str::<BootDocument>(user_data)
        .ok()
        .map(|document| document.environment)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_reads_back_and_is_bounded() {
        let environment = BTreeMap::from([
            (
                "NESSA_RUNNER_URL".to_owned(),
                "wss://acme.example/runner".to_owned(),
            ),
            ("ODD".to_owned(), "a 'b' \"c\" $(d) \n e".to_owned()),
        ]);
        let data = user_data(environment.clone()).unwrap();
        assert!(data.len() < MAX_USER_DATA_BYTES);
        let large = BTreeMap::from([("BIG".to_owned(), "x".repeat(MAX_USER_DATA_BYTES))]);
        assert!(matches!(
            user_data(large),
            Err(SandboxError::InvalidSpec(_))
        ));
        assert_eq!(
            super::environment(r#"{"environment":{"A":"b"}}"#),
            Some(BTreeMap::from([("A".to_owned(), "b".to_owned())]))
        );
        assert_eq!(super::environment(r#"{"environment":{},"more":1}"#), None);
        assert_eq!(super::environment("#!/bin/sh"), None);
    }
}
