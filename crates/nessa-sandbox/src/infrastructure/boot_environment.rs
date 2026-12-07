use std::collections::BTreeMap;

use crate::{
    application::{SandboxError, SecretSource},
    domain::{EnvName, EnvValue, SandboxSpec},
    infrastructure::runner_cli::provider_environment,
};

const EXPORT: &str = "export ";
const QUOTE: char = '\'';
const QUOTE_INSIDE: &str = "'\\''";

pub async fn revealed(
    spec: &SandboxSpec,
    secrets: &dyn SecretSource,
    restore: Option<(&str, &[u8; 32])>,
) -> Result<BTreeMap<String, String>, SandboxError> {
    let mut environment = BTreeMap::new();
    for (name, value) in &spec.environment {
        let value = match value {
            EnvValue::Literal(text) => text.clone(),
            EnvValue::Secret(secret) => secrets.reveal(secret).await?.expose().to_owned(),
        };
        environment.insert(name.as_str().to_owned(), value);
    }
    environment.extend(provider_environment(spec, restore)?);
    Ok(environment)
}

pub fn text(
    environment: BTreeMap<String, String>,
    max_bytes: usize,
    holder: &str,
) -> Result<String, SandboxError> {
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
    if text.len() > max_bytes {
        return Err(SandboxError::InvalidSpec(format!(
            "the boot environment is {} bytes; {holder} holds {max_bytes}",
            text.len()
        )));
    }
    Ok(text)
}

pub fn environment(text: &str) -> Option<BTreeMap<String, String>> {
    let mut environment = BTreeMap::new();
    let mut rest = text;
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

    const MAX: usize = 16 * 1024;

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
        let data = text(environment.clone(), MAX, "the test").unwrap();
        assert!(data.len() < MAX);
        assert_eq!(super::environment(&data), Some(environment));
        let large = BTreeMap::from([("BIG".to_owned(), "x".repeat(MAX))]);
        assert!(matches!(
            text(large, MAX, "the test"),
            Err(SandboxError::InvalidSpec(_))
        ));
        for name in ["lower", "A B", "A\n", "", "1A", "A=B"] {
            assert!(
                matches!(
                    text(
                        BTreeMap::from([(name.to_owned(), "x".to_owned())]),
                        MAX,
                        "the test"
                    ),
                    Err(SandboxError::InvalidSpec(_))
                ),
                "{name:?}"
            );
        }
        assert!(matches!(
            text(
                BTreeMap::from([("A".to_owned(), "x\0y".to_owned())]),
                MAX,
                "the test"
            ),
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
