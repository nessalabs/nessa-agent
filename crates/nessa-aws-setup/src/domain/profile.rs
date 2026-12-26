use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileKind {
    Console,
    Keys,
    SingleSignOn,
    AssumedRole,
    Process,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignedIn {
    Console {
        session: String,
    },
    IdentityCenter {
        session: Option<String>,
        start_url: String,
        region: String,
        account: String,
        role: String,
    },
}

impl SignedIn {
    pub fn account(&self) -> Option<&str> {
        match self {
            Self::Console { session } => session
                .split(':')
                .nth(4)
                .filter(|account| is_account(account)),
            Self::IdentityCenter { account, .. } => {
                Some(account.as_str()).filter(|account| is_account(account))
            }
        }
    }

    pub fn same_access(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Console { session }, Self::Console { session: other }) => session == other,
            (
                Self::IdentityCenter {
                    start_url,
                    region,
                    account,
                    role,
                    ..
                },
                Self::IdentityCenter {
                    start_url: other_url,
                    region: other_region,
                    account: other_account,
                    role: other_role,
                    ..
                },
            ) => {
                (start_url, region, account, role)
                    == (other_url, other_region, other_account, other_role)
            }
            _ => false,
        }
    }

    pub fn identity(&self) -> Option<&str> {
        let identity = match self {
            Self::Console { session } => {
                let resource = session.splitn(6, ':').nth(5).unwrap_or(session);
                resource.rsplit('/').next().unwrap_or(resource)
            }
            Self::IdentityCenter { role, .. } => role,
        };
        Some(identity).filter(|identity| (1..=IDENTITY_MAX_BYTES).contains(&identity.len()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    pub name: String,
    pub region: Option<String>,
    pub kind: ProfileKind,
    pub signed_in: Option<SignedIn>,
}

const READ_FIELDS: [&str; 7] = [
    "login_session",
    "region",
    "sso_account_id",
    "sso_region",
    "sso_role_name",
    "sso_session",
    "sso_start_url",
];

#[derive(Default)]
struct Section {
    fields: BTreeMap<&'static str, String>,
    keys: bool,
    role: bool,
    process: bool,
}

impl Section {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    fn kind(&self) -> ProfileKind {
        if self.field("sso_session").is_some() || self.field("sso_start_url").is_some() {
            ProfileKind::SingleSignOn
        } else if self.role {
            ProfileKind::AssumedRole
        } else if self.process {
            ProfileKind::Process
        } else if self.keys {
            ProfileKind::Keys
        } else if self.field("login_session").is_some() {
            ProfileKind::Console
        } else {
            ProfileKind::Other
        }
    }

    fn signed_in(&self, sessions: &BTreeMap<String, Section>) -> Option<SignedIn> {
        match self.kind() {
            ProfileKind::Console => Some(SignedIn::Console {
                session: self.field("login_session")?.to_owned(),
            }),
            ProfileKind::SingleSignOn => {
                let session = self.field("sso_session");
                let center = match session {
                    Some(name) => sessions.get(name)?,
                    None => self,
                };
                let region = center.field("sso_region")?;
                let account = self.field("sso_account_id")?;
                (is_region(region) && is_account(account)).then_some(())?;
                Some(SignedIn::IdentityCenter {
                    session: session.map(str::to_owned),
                    start_url: center.field("sso_start_url")?.to_owned(),
                    region: region.to_owned(),
                    account: account.to_owned(),
                    role: self.field("sso_role_name")?.to_owned(),
                })
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum File {
    Config,
    Credentials,
}

enum Header {
    Profile(String),
    Session(String),
}

fn header_of(header: &str, file: File) -> Option<Header> {
    let header = header.trim();
    let profile = |name: &str| is_profile_name(name).then(|| Header::Profile(name.to_owned()));
    if file == File::Credentials || header == "default" {
        return profile(header);
    }
    let (kind, name) = header.split_once(char::is_whitespace)?;
    let name = name.trim();
    match kind {
        "profile" => profile(name),
        "sso-session" if is_profile_name(name) => Some(Header::Session(name.to_owned())),
        _ => None,
    }
}

#[derive(Default)]
struct Sections {
    profiles: BTreeMap<String, Section>,
    sessions: BTreeMap<String, Section>,
}

fn read(text: &str, file: File, sections: &mut Sections) {
    let mut current: Option<Header> = None;
    for line in text.lines() {
        let line = line.trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            current = header
                .split_once(']')
                .and_then(|(name, _)| header_of(name, file));
            match &current {
                Some(Header::Profile(name)) => {
                    sections.profiles.entry(name.clone()).or_default();
                }
                Some(Header::Session(name)) => {
                    sections.sessions.entry(name.clone()).or_default();
                }
                None => {}
            }
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let section = match &current {
            Some(Header::Profile(name)) => sections.profiles.get_mut(name),
            Some(Header::Session(name)) => sections.sessions.get_mut(name),
            None => None,
        };
        let Some(section) = section else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "aws_access_key_id" => section.keys = true,
            "role_arn" => section.role = true,
            "credential_process" => section.process = true,
            "region" if !is_region(value) => {}
            key if file == File::Config => {
                if let Some(known) = READ_FIELDS.iter().find(|known| **known == key) {
                    section.fields.insert(known, value.to_owned());
                }
            }
            _ => {}
        }
    }
}

pub const PROFILE_NAME_MAX_BYTES: usize = 128;
pub const IDENTITY_MAX_BYTES: usize = 512;
pub const ACCOUNT_DIGITS: usize = 12;
pub const REGION_MIN_BYTES: usize = 5;
pub const REGION_MAX_BYTES: usize = 32;

pub fn is_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= PROFILE_NAME_MAX_BYTES
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.@:/+=,%".contains(&byte))
}

pub fn is_account(text: &str) -> bool {
    text.len() == ACCOUNT_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub const START_URL_MAX_BYTES: usize = 256;

pub fn start_url(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = text.strip_prefix("https://").unwrap_or(text);
    let rest = rest.split(['#', '?']).next().unwrap_or(rest);
    let rest = rest.trim_end_matches('/');
    let host = rest.split('/').next().unwrap_or(rest);
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~/%".contains(&byte);
    let is_host = host.contains('.')
        && host
            .split('.')
            .all(|label| !label.is_empty() && !label.contains(['_', '~', '%']));
    let url = format!("https://{rest}");
    (is_host && rest.bytes().all(plain) && url.len() <= START_URL_MAX_BYTES).then_some(url)
}

pub fn is_region(text: &str) -> bool {
    (REGION_MIN_BYTES..=REGION_MAX_BYTES).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && text
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
}

pub fn profiles(config: &str, credentials: &str) -> Vec<Profile> {
    let mut sections = Sections::default();
    read(config, File::Config, &mut sections);
    read(credentials, File::Credentials, &mut sections);
    let Sections { profiles, sessions } = sections;
    profiles
        .into_iter()
        .map(|(name, section)| Profile {
            kind: section.kind(),
            region: section.field("region").map(str::to_owned),
            signed_in: section.signed_in(&sessions),
            name,
        })
        .collect()
}

pub fn center_session(config: &str, start_url: &str, region: &str) -> Option<String> {
    let mut sections = Sections::default();
    read(config, File::Config, &mut sections);
    sections
        .sessions
        .into_iter()
        .find(|(_, section)| {
            section.field("sso_start_url") == Some(start_url)
                && section.field("sso_region") == Some(region)
        })
        .map(|(name, _)| name)
}

pub fn center_sessions(config: &str) -> Vec<String> {
    let mut sections = Sections::default();
    read(config, File::Config, &mut sections);
    sections.sessions.into_keys().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "\
[default]
region = us-east-1
output = json

# the team account
[profile team]
region=eu-west-1
sso_session = corp
sso_account_id = 111122223333

[sso-session corp]
sso_start_url = https://example.awsapps.com/start
sso_region = us-east-1

[profile deploy]
role_arn = arn:aws:iam::111122223333:role/Deploy
source_profile = default
s3 =
  max_concurrent_requests = 20
  region = not-a-profile-region

[profile helper]
credential_process = /usr/local/bin/keys --for helper
region = EU-WEST-1
[profile bad name]
region = us-west-2
";

    const CREDENTIALS: &str = "\
[default]
aws_access_key_id = AKIAEXAMPLE
aws_secret_access_key = never-shown

[ci]
aws_access_key_id=AKIAEXAMPLE2
aws_secret_access_key=never-shown
region = us-west-2
";

    fn named<'a>(profiles: &'a [Profile], name: &str) -> &'a Profile {
        profiles
            .iter()
            .find(|profile| profile.name == name)
            .unwrap_or_else(|| panic!("profile {name}"))
    }

    #[test]
    fn spec_awssign_005_a_company_address_reads_however_it_was_pasted() {
        for text in [
            "https://corp.awsapps.com/start",
            " corp.awsapps.com/start/ ",
            "https://corp.awsapps.com/start/#/?tab=accounts",
        ] {
            assert_eq!(
                start_url(text).as_deref(),
                Some("https://corp.awsapps.com/start"),
                "{text}"
            );
        }
        for text in [
            "",
            "corp",
            "http://corp.awsapps.com/start",
            "https://user@corp.awsapps.com/start",
            "corp.awsapps.com\n[x]",
            "https://.awsapps.com",
        ] {
            assert_eq!(start_url(text), None, "{text}");
        }
        assert_eq!(
            start_url(&format!("a.b/{}", "c".repeat(START_URL_MAX_BYTES))),
            None
        );
    }

    #[test]
    fn spec_awsdep_012_profiles_come_from_both_files_with_their_region_and_kind() {
        let found = profiles(CONFIG, CREDENTIALS);
        let names: Vec<&str> = found.iter().map(|profile| profile.name.as_str()).collect();
        assert_eq!(names, ["ci", "default", "deploy", "helper", "team"]);
        assert_eq!(
            *named(&found, "default"),
            Profile {
                name: "default".to_owned(),
                region: Some("us-east-1".to_owned()),
                kind: ProfileKind::Keys,
                signed_in: None,
            }
        );
        assert_eq!(named(&found, "team").kind, ProfileKind::SingleSignOn);
        assert_eq!(named(&found, "team").region.as_deref(), Some("eu-west-1"));
        assert_eq!(named(&found, "deploy").kind, ProfileKind::AssumedRole);
        assert_eq!(named(&found, "deploy").region, None);
        assert_eq!(named(&found, "helper").kind, ProfileKind::Process);
        assert_eq!(named(&found, "helper").region, None);
        assert_eq!(named(&found, "ci").kind, ProfileKind::Keys);
        assert_eq!(named(&found, "ci").region, None);
    }

    #[test]
    fn spec_awsdep_012_no_secret_is_read_into_a_profile() {
        let found = profiles(CONFIG, CREDENTIALS);
        assert!(!format!("{found:?}").contains("never-shown"));
        assert!(!format!("{found:?}").contains("AKIA"));
    }

    #[test]
    fn spec_awsdep_012_missing_files_list_no_profiles() {
        assert!(profiles("", "").is_empty());
    }

    const SIGNED_IN: &str = "\
[default]
login_session = arn:aws:sts::111122223333:assumed-role/Admin/ada
region = us-west-2

[profile root]
login_session = arn:aws:iam::111122223333:root

[profile company]
sso_session = corp
sso_account_id = 444455556666
sso_role_name = Builder

[profile older]
sso_start_url = https://older.awsapps.com/start
sso_region = eu-west-1
sso_account_id = 444455556666
sso_role_name = Reader

[profile lost]
sso_session = gone
sso_account_id = 444455556666
sso_role_name = Reader

[profile keyed]
login_session = arn:aws:iam::111122223333:user/ada
aws_access_key_id = AKIAEXAMPLE

[sso-session corp]
sso_start_url = https://corp.awsapps.com/start
sso_region = us-east-1
";

    #[test]
    fn spec_awssign_001_a_signed_in_profile_says_its_account_and_who_it_is() {
        let found = profiles(SIGNED_IN, "");
        let who = |name: &str| {
            let profile = named(&found, name);
            let signed_in = profile.signed_in.as_ref();
            (
                profile.kind,
                signed_in.and_then(SignedIn::account).map(str::to_owned),
                signed_in.and_then(|signed_in| signed_in.identity().map(str::to_owned)),
            )
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            who("default"),
            (ProfileKind::Console, some("111122223333"), some("ada"))
        );
        assert_eq!(
            who("root"),
            (ProfileKind::Console, some("111122223333"), some("root"))
        );
        assert_eq!(
            who("company"),
            (
                ProfileKind::SingleSignOn,
                some("444455556666"),
                some("Builder")
            )
        );
        assert_eq!(
            who("older"),
            (
                ProfileKind::SingleSignOn,
                some("444455556666"),
                some("Reader")
            )
        );
        assert_eq!(who("lost"), (ProfileKind::SingleSignOn, None, None));
        assert_eq!(who("keyed"), (ProfileKind::Keys, None, None));
    }

    #[test]
    fn a_company_sign_in_is_found_by_its_address_and_region() {
        let start = "https://corp.awsapps.com/start";
        assert_eq!(
            center_session(SIGNED_IN, start, "us-east-1").as_deref(),
            Some("corp")
        );
        assert_eq!(center_session(SIGNED_IN, start, "eu-west-1"), None);
        assert_eq!(center_sessions(SIGNED_IN), ["corp"]);
    }
}
