//! `nessa host ...` read into a typed invocation at the edge.
use nessa_ssh_forward::domain::SshAlias;
use std::path::PathBuf;

pub const USAGE: &str = "host takes list | add ALIAS [--bundle PATH | --version V] | update ALIAS [--bundle PATH | --version V] | status ALIAS | remove ALIAS [--uninstall [--purge]] | open ALIAS, and optionally --json and --credential-file PATH";

/// Where the bundle an add or update installs comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleSource {
    /// This build's own published release (the latest one when this build
    /// was never published).
    Own,
    /// A published release, named.
    Version(String),
    /// A bundle file on this computer.
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAction {
    List,
    Add {
        alias: SshAlias,
        bundle: BundleSource,
    },
    Update {
        alias: SshAlias,
        bundle: BundleSource,
    },
    Status {
        alias: SshAlias,
    },
    /// `uninstall` is `Some(purge)` with `--uninstall`.
    Remove {
        alias: SshAlias,
        uninstall: Option<bool>,
    },
    Open {
        alias: SshAlias,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInvocation {
    pub action: HostAction,
    /// Print the receipt as JSON instead of a sentence.
    pub json: bool,
    pub credential_file: Option<PathBuf>,
}

fn usage() -> String {
    USAGE.to_owned()
}

pub fn parse(args: &[String]) -> Result<HostInvocation, String> {
    let (verb, rest) = args.split_first().ok_or_else(usage)?;
    let mut alias = None;
    let mut json = false;
    let mut credential_file = None;
    let mut bundle = None;
    let mut version = None;
    let mut uninstall = false;
    let mut purge = false;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let mut value = |seen: bool| -> Result<String, String> {
            if seen {
                return Err(format!("{word} is given twice"));
            }
            words
                .next()
                .filter(|value| !value.starts_with('-'))
                .cloned()
                .ok_or_else(|| format!("{word} takes a value"))
        };
        match word.as_str() {
            "--json" if !json => json = true,
            "--uninstall" if !uninstall => uninstall = true,
            "--purge" if !purge => purge = true,
            "--credential-file" => {
                credential_file = Some(PathBuf::from(value(credential_file.is_some())?))
            }
            "--bundle" => bundle = Some(PathBuf::from(value(bundle.is_some())?)),
            "--version" => version = Some(value(version.is_some())?),
            other if !other.starts_with('-') && alias.is_none() => {
                alias = Some(
                    SshAlias::parse(other)
                        .map_err(|_| format!("{other:?} is not an ssh host name"))?,
                );
            }
            _ => return Err(usage()),
        }
    }
    let takes_bundle = matches!(verb.as_str(), "add" | "update");
    if (!takes_bundle && (bundle.is_some() || version.is_some()))
        || (bundle.is_some() && version.is_some())
        || (verb != "remove" && (uninstall || purge))
        || (purge && !uninstall)
    {
        return Err(usage());
    }
    if let Some(version) = &version {
        if version.is_empty()
            || version.len() > 64
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
        {
            return Err("--version takes a release version, such as 0.3.1".into());
        }
    }
    let source = match (bundle, version) {
        (Some(path), _) => BundleSource::File(path),
        (_, Some(version)) => BundleSource::Version(version),
        _ => BundleSource::Own,
    };
    let action = match (verb.as_str(), alias) {
        ("list", None) => HostAction::List,
        ("add", Some(alias)) => HostAction::Add {
            alias,
            bundle: source,
        },
        ("update", Some(alias)) => HostAction::Update {
            alias,
            bundle: source,
        },
        ("status", Some(alias)) => HostAction::Status { alias },
        ("remove", Some(alias)) => HostAction::Remove {
            alias,
            uninstall: uninstall.then_some(purge),
        },
        ("open", Some(alias)) => HostAction::Open { alias },
        _ => return Err(usage()),
    };
    Ok(HostInvocation {
        action,
        json,
        credential_file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<HostInvocation, String> {
        parse(
            &text
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn each_command_reads_its_own_flags() {
        let alias = SshAlias::parse("box").unwrap();
        assert_eq!(read("list --json").unwrap().action, HostAction::List);
        assert_eq!(
            read("add box --bundle /tmp/b.tar.zst").unwrap().action,
            HostAction::Add {
                alias: alias.clone(),
                bundle: BundleSource::File("/tmp/b.tar.zst".into())
            }
        );
        assert_eq!(
            read("update box --version 0.3.1").unwrap().action,
            HostAction::Update {
                alias: alias.clone(),
                bundle: BundleSource::Version("0.3.1".into())
            }
        );
        assert_eq!(
            read("remove box --uninstall --purge").unwrap().action,
            HostAction::Remove {
                alias: alias.clone(),
                uninstall: Some(true)
            }
        );
        assert_eq!(
            read("remove box").unwrap().action,
            HostAction::Remove {
                alias,
                uninstall: None
            }
        );
    }

    #[test]
    fn mixed_or_misplaced_flags_are_refused() {
        for text in [
            "list box",
            "add",
            "add box --bundle a --version 1",
            "status box --bundle a",
            "remove box --purge",
            "open box --uninstall",
            "add -oProxyCommand=x",
            "add box other",
            "add box --version ../x",
            "add box --json --json",
            "frobnicate box",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }
}
