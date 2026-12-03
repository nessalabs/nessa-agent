/// A host as the person's `~/.ssh/config` names it. It is handed to `ssh`
/// after `--`, and printed back to the person, so it holds only characters
/// that need no quoting anywhere it goes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SshAlias(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidAlias;

impl std::fmt::Display for InvalidAlias {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "an ssh host name is 1 to 255 letters, digits, '.', '_', '-', '@' or ':', not starting with '-'",
        )
    }
}

impl std::error::Error for InvalidAlias {}

impl SshAlias {
    pub fn parse(text: &str) -> Result<Self, InvalidAlias> {
        let fits = !text.is_empty()
            && text.len() <= 255
            && !text.starts_with('-')
            && text.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'@' | b':')
            });
        if fits {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidAlias)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SshAlias {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_holds_only_characters_that_need_no_quoting() {
        for good in ["box", "lab.example.com", "me@box", "box-2", "h_1:22"] {
            assert_eq!(SshAlias::parse(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "-oProxyCommand=x",
            "a b",
            "a;b",
            "a$(x)",
            "a\nb",
            "*",
            "a/b",
        ] {
            assert_eq!(SshAlias::parse(bad), Err(InvalidAlias), "{bad:?}");
        }
        assert!(SshAlias::parse(&"a".repeat(256)).is_err());
    }
}
