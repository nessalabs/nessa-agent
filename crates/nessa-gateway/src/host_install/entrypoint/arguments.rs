use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptNonce(String);

impl ReceiptNonce {
    pub fn parse(text: &str) -> Result<Self, String> {
        if (8..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric()) {
            Ok(Self(text.to_owned()))
        } else {
            Err("--nonce takes 8 to 128 letters or digits".into())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceAction {
    Stage {
        archive: PathBuf,
        sha256: String,
        version: String,
    },
    Activate {
        version: String,
    },
    Status,
    Repair,
    Drain,
    Reopen,
    Credential {
        gateway: String,
        client: String,
    },
    Identity,
    LoginCode,
    Revoke {
        credential: String,
    },
    Prune,
    Uninstall {
        purge: bool,
        gateway: Option<String>,
    },
}

impl ServiceAction {
    pub fn mutates(&self) -> bool {
        !matches!(self, Self::Status | Self::Identity)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceInvocation {
    pub nonce: ReceiptNonce,
    pub action: ServiceAction,
}

pub const USAGE: &str = "service takes stage --archive PATH --sha256 HEX --version V | activate --version NAME | status | repair | drain | reopen | credential --gateway ID --client KEY | identity | login-code | revoke --credential browser-ID | prune | uninstall [--purge] [--gateway ID], and --nonce N";

pub fn parse(args: &[String]) -> Result<ServiceInvocation, String> {
    let [verb, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut options: Vec<(&str, Option<&str>)> = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let flag = word.as_str();
        if options.iter().any(|(seen, _)| *seen == flag) {
            return Err(format!("{flag} given twice"));
        }
        match flag {
            "--purge" => options.push((flag, None)),
            "--nonce" | "--archive" | "--sha256" | "--version" | "--gateway" | "--client"
            | "--credential" => {
                let value = words
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{flag} takes a value"))?;
                options.push((flag, Some(value.as_str())));
            }
            _ => return Err(USAGE.into()),
        }
    }
    let take = |flag: &str| {
        options
            .iter()
            .find(|(seen, _)| *seen == flag)
            .and_then(|(_, value)| *value)
    };
    let allowed: &[&str] = match verb.as_str() {
        "stage" => &["--nonce", "--archive", "--sha256", "--version"],
        "activate" => &["--nonce", "--version"],
        "credential" => &["--nonce", "--gateway", "--client"],
        "uninstall" => &["--nonce", "--purge", "--gateway"],
        "revoke" => &["--nonce", "--credential"],
        "status" | "repair" | "drain" | "reopen" | "identity" | "login-code" | "prune" => {
            &["--nonce"]
        }
        _ => return Err(USAGE.into()),
    };
    if let Some((flag, _)) = options.iter().find(|(flag, _)| !allowed.contains(flag)) {
        return Err(format!("{verb} does not take {flag}"));
    }
    let nonce = ReceiptNonce::parse(take("--nonce").ok_or("--nonce is required")?)?;
    let required = |flag: &str| {
        take(flag)
            .map(str::to_owned)
            .ok_or_else(|| format!("{verb} needs {flag}"))
    };
    let action = match verb.as_str() {
        "stage" => {
            let archive = PathBuf::from(required("--archive")?);
            if !archive.is_absolute() {
                return Err("--archive takes an absolute path".into());
            }
            ServiceAction::Stage {
                archive,
                sha256: required("--sha256")?,
                version: required("--version")?,
            }
        }
        "activate" => ServiceAction::Activate {
            version: required("--version")?,
        },
        "credential" => ServiceAction::Credential {
            gateway: required("--gateway")?,
            client: {
                let client = required("--client")?;
                if client.is_empty()
                    || client.len() > 64
                    || !client
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                {
                    return Err("--client takes up to 64 letters, digits or '-'".into());
                }
                client
            },
        },
        "uninstall" => ServiceAction::Uninstall {
            purge: options.iter().any(|(flag, _)| *flag == "--purge"),
            gateway: take("--gateway").map(str::to_owned),
        },
        "status" => ServiceAction::Status,
        "repair" => ServiceAction::Repair,
        "drain" => ServiceAction::Drain,
        "reopen" => ServiceAction::Reopen,
        "identity" => ServiceAction::Identity,
        "login-code" => ServiceAction::LoginCode,
        "revoke" => ServiceAction::Revoke {
            credential: {
                let credential = required("--credential")?;
                let id = credential.strip_prefix("browser-").unwrap_or_default();
                if id.is_empty()
                    || id.len() > 64
                    || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                {
                    return Err("--credential takes a browser credential id, browser-<uuid>".into());
                }
                credential
            },
        },
        _ => ServiceAction::Prune,
    };
    Ok(ServiceInvocation { nonce, action })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn parses_each_subcommand_with_its_nonce() {
        let archive = std::env::temp_dir().join("b.tar.zst");
        let mut stage = words("stage --archive");
        stage.push(archive.display().to_string());
        stage.extend(words("--sha256 ab --version 0.2.1 --nonce abcdefgh"));
        let stage = parse(&stage).unwrap();
        assert_eq!(stage.nonce.as_str(), "abcdefgh");
        assert_eq!(
            stage.action,
            ServiceAction::Stage {
                archive,
                sha256: "ab".into(),
                version: "0.2.1".into(),
            }
        );
        assert_eq!(
            parse(&words(
                "credential --gateway g --client laptop-1 --nonce 12345678"
            ))
            .unwrap()
            .action,
            ServiceAction::Credential {
                gateway: "g".into(),
                client: "laptop-1".into(),
            }
        );
        assert_eq!(
            parse(&words("uninstall --purge --nonce 12345678"))
                .unwrap()
                .action,
            ServiceAction::Uninstall {
                purge: true,
                gateway: None
            }
        );
        assert_eq!(
            parse(&words("uninstall --gateway g --nonce 12345678"))
                .unwrap()
                .action,
            ServiceAction::Uninstall {
                purge: false,
                gateway: Some("g".into())
            }
        );
        for verb in ["status", "repair", "drain", "reopen", "identity", "prune"] {
            parse(&words(&format!("{verb} --nonce 12345678"))).unwrap();
        }
        assert_eq!(
            parse(&words("login-code --nonce 12345678")).unwrap().action,
            ServiceAction::LoginCode
        );
        assert_eq!(
            parse(&words(
                "revoke --credential browser-0b5e-11aa --nonce 12345678"
            ))
            .unwrap()
            .action,
            ServiceAction::Revoke {
                credential: "browser-0b5e-11aa".into()
            }
        );
        for other in ["host-client:laptop", "browser-", "browser-x/y", "owner"] {
            assert!(parse(&words(&format!(
                "revoke --credential {other} --nonce 12345678"
            )))
            .is_err());
        }
    }

    #[test]
    fn refuses_missing_nonce_unknown_flags_and_relative_archives() {
        assert!(parse(&words("status")).is_err());
        assert!(parse(&words("status --nonce short")).is_err());
        assert!(parse(&words("status --nonce 12345678 --purge")).is_err());
        assert!(parse(&words("activate --nonce 12345678")).is_err());
        assert!(parse(&words(
            "stage --archive b.tar.zst --sha256 ab --version 1 --nonce 12345678"
        ))
        .is_err());
        assert!(parse(&words("status --nonce 12345678 --nonce 12345678")).is_err());
        assert!(parse(&words(
            "credential --gateway g --client a/b --nonce 12345678"
        ))
        .is_err());
        assert!(parse(&words("explode --nonce 12345678")).is_err());
    }
}
