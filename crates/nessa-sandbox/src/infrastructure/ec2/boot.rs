use std::collections::BTreeMap;

use super::query::UserData;
use crate::{application::SandboxError, domain::EnvName};

pub const MAX_USER_DATA_BYTES: usize = 16 * 1024;

const EXPORT: &str = "export ";
const QUOTE: char = '\'';
const QUOTE_INSIDE: &str = "'\\''";

pub fn user_data(environment: BTreeMap<String, String>) -> Result<UserData, SandboxError> {
    let mut text = String::new();
    for (name, value) in environment {
        let name = EnvName::new(name)
            .map_err(|error| SandboxError::InvalidSpec(format!("boot environment: {error}")))?;
        if value.contains('\0') {
            return Err(SandboxError::InvalidSpec(format!(
                "boot environment: {} holds a NUL byte",
                name.as_str()
            )));
        }
        text.push_str(EXPORT);
        text.push_str(name.as_str());
        text.push('=');
        text.push(QUOTE);
        text.push_str(&value.replace(QUOTE, QUOTE_INSIDE));
        text.push(QUOTE);
        text.push('\n');
    }
    if text.len() > MAX_USER_DATA_BYTES {
        return Err(SandboxError::InvalidSpec(format!(
            "the boot environment is {} bytes; EC2 user data holds {MAX_USER_DATA_BYTES}",
            text.len()
        )));
    }
    Ok(UserData::new(text))
}

pub fn environment(user_data: &str) -> Option<BTreeMap<String, String>> {
    let mut environment = BTreeMap::new();
    let mut rest = user_data;
    while !rest.is_empty() {
        let (name, after) = rest.strip_prefix(EXPORT)?.split_once('=')?;
        let name = EnvName::new(name).ok()?;
        let mut value = String::new();
        let mut after = after.strip_prefix(QUOTE)?;
        loop {
            let (part, tail) = after.split_once(QUOTE)?;
            value.push_str(part);
            match tail.strip_prefix("\\''") {
                Some(more) => {
                    value.push(QUOTE);
                    after = more;
                }
                None => {
                    rest = tail.strip_prefix('\n')?;
                    break;
                }
            }
        }
        if environment
            .insert(name.as_str().to_owned(), value)
            .is_some()
        {
            return None;
        }
    }
    Some(environment)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_esbx_007_the_environment_reads_back_and_is_bounded() {
        let environment = BTreeMap::from([
            (
                "NESSA_RUNNER_URL".to_owned(),
                "wss://acme.example/runner".to_owned(),
            ),
            (
                "ODD".to_owned(),
                "a 'b' \"c\" $(d) `e` \\ \n f''".to_owned(),
            ),
            ("EMPTY".to_owned(), String::new()),
            ("QUOTE".to_owned(), "'".to_owned()),
        ]);
        let data = user_data(environment.clone()).unwrap();
        assert!(data.len() < MAX_USER_DATA_BYTES);
        assert_eq!(super::environment(data.expose()), Some(environment));
        let large = BTreeMap::from([("BIG".to_owned(), "x".repeat(MAX_USER_DATA_BYTES))]);
        assert!(matches!(
            user_data(large),
            Err(SandboxError::InvalidSpec(_))
        ));
        for name in ["lower", "A B", "A\n", "", "1A", "A=B"] {
            assert!(
                matches!(
                    user_data(BTreeMap::from([(name.to_owned(), "x".to_owned())])),
                    Err(SandboxError::InvalidSpec(_))
                ),
                "{name:?}"
            );
        }
        assert!(matches!(
            user_data(BTreeMap::from([("A".to_owned(), "x\0y".to_owned())])),
            Err(SandboxError::InvalidSpec(_))
        ));
        assert_eq!(
            super::environment("export A='b'\n"),
            Some(BTreeMap::from([("A".to_owned(), "b".to_owned())]))
        );
        for text in [
            "export A='b'",
            "export A='b'\nrm -rf /\n",
            "export A='b'; id\n",
            "export a='b'\n",
            "export A=b\n",
            "export A='b'\nexport A='c'\n",
            "#!/bin/sh\n",
        ] {
            assert_eq!(super::environment(text), None, "{text:?}");
        }
        assert_eq!(super::environment(""), Some(BTreeMap::new()));
    }
}
