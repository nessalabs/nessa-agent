use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VersionName(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidVersion;

impl std::fmt::Display for InvalidVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a version is letters, digits, '.', '+', '_' or '-', then '-' and eight lowercase hex digits of its sha256")
    }
}

impl VersionName {
    pub fn staged(version: &str, sha256: &str) -> Result<Self, InvalidVersion> {
        if sha256.len() != 64
            || !sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(InvalidVersion);
        }
        Self::parse(&format!("{version}-{}", &sha256[..8]))
    }

    pub fn parse(name: &str) -> Result<Self, InvalidVersion> {
        let (version, digest) = name.rsplit_once('-').ok_or(InvalidVersion)?;
        let version_ok = !version.is_empty()
            && version.len() <= 64
            && !version.starts_with('.')
            && version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'_' | b'-'));
        let digest_ok = digest.len() == 8
            && digest
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if version_ok && digest_ok {
            Ok(Self(name.to_owned()))
        } else {
            Err(InvalidVersion)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn version(&self) -> &str {
        self.0
            .rsplit_once('-')
            .map_or(&self.0, |(version, _)| version)
    }
}

impl TryFrom<String> for VersionName {
    type Error = InvalidVersion;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<VersionName> for String {
    fn from(value: VersionName) -> Self {
        value.0
    }
}

impl std::fmt::Display for VersionName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staged_name_is_the_version_and_eight_digest_digits() {
        let name = VersionName::staged("0.2.1", &"ab".repeat(32)).unwrap();
        assert_eq!(name.as_str(), "0.2.1-abababab");
        assert_eq!(name.version(), "0.2.1");
        assert_eq!(
            VersionName::parse("0.2.1-rc.1-0123abcd").unwrap().version(),
            "0.2.1-rc.1"
        );
    }

    #[test]
    fn names_that_could_leave_the_versions_directory_are_refused() {
        for name in [
            "../x-0123abcd",
            "0.2.1",
            "a/b-0123abcd",
            "-0123abcd",
            ".-0123abcd",
            "0.2.1-0123ABCD",
        ] {
            assert_eq!(VersionName::parse(name), Err(InvalidVersion), "{name}");
        }
        assert!(VersionName::staged("0.2.1", "short").is_err());
    }
}
