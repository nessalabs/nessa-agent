use std::fmt;

const LONGEST_NAME: usize = 40;
const MARK_BYTES: usize = 8;
const LONGEST_ID: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NameError;

impl fmt::Display for NameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a name this can carry")
    }
}

impl std::error::Error for NameError {}

fn plain(text: &str) -> Result<String, NameError> {
    let bytes = text.as_bytes();
    let word = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let ends = bytes.first().is_some_and(word) && bytes.last().is_some_and(word);
    if !ends || bytes.len() > LONGEST_NAME || !bytes.iter().all(|byte| word(byte) || *byte == b'-')
    {
        return Err(NameError);
    }
    Ok(text.to_owned())
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GroupName(String);

impl GroupName {
    pub fn parse(text: &str) -> Result<Self, NameError> {
        plain(text).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn unreadable() -> Self {
        Self("unreadable".to_owned())
    }

    pub fn machine(&self, index: u16) -> String {
        format!("nessa-{}-{index}", self.0)
    }
}

impl fmt::Display for GroupName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct JobName(String);

impl JobName {
    pub fn parse(text: &str) -> Result<Self, NameError> {
        plain(text).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MachineId(String);

impl MachineId {
    pub fn parse(text: &str) -> Result<Self, NameError> {
        let known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
        if text.is_empty() || text.len() > LONGEST_ID || !text.bytes().all(known) {
            return Err(NameError);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AskMark(String);

impl AskMark {
    pub fn of(digest: &[u8]) -> Self {
        Self(
            digest
                .iter()
                .take(MARK_BYTES)
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        )
    }

    pub fn unreadable() -> Self {
        Self::of(&[])
    }

    pub fn parse(text: &str) -> Result<Self, NameError> {
        let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if text.len() != MARK_BYTES * 2 || !text.bytes().all(hex) {
            return Err(NameError);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_short_lower_case_words() {
        for good in ["a", "sweep-1", &"a".repeat(40)] {
            assert_eq!(GroupName::parse(good).unwrap().as_str(), good);
            assert_eq!(JobName::parse(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "-a",
            "a-",
            "A",
            "a b",
            "a'b",
            "a/b",
            "é",
            &"a".repeat(41),
        ] {
            assert_eq!(GroupName::parse(bad), Err(NameError), "{bad:?}");
            assert_eq!(JobName::parse(bad), Err(NameError), "{bad:?}");
        }
    }

    #[test]
    fn a_machine_id_can_name_a_file() {
        assert!(MachineId::parse("sb-Ab_1").is_ok());
        for bad in ["", "..", "a/b", "a.b", &"a".repeat(129)] {
            assert_eq!(MachineId::parse(bad), Err(NameError), "{bad:?}");
        }
    }

    #[test]
    fn the_longest_machine_name_fits_both_providers() {
        let name = GroupName::parse(&"a".repeat(40)).unwrap();
        assert!(name.machine(u16::MAX).len() < 64);
    }
}
