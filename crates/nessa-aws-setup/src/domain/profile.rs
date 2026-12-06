use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileKind {
    Keys,
    SingleSignOn,
    AssumedRole,
    Process,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    pub name: String,
    pub region: Option<String>,
    pub kind: ProfileKind,
}

#[derive(Default)]
struct Section {
    region: Option<String>,
    keys: bool,
    single_sign_on: bool,
    role: bool,
    process: bool,
}

impl Section {
    fn kind(&self) -> ProfileKind {
        if self.single_sign_on {
            ProfileKind::SingleSignOn
        } else if self.role {
            ProfileKind::AssumedRole
        } else if self.process {
            ProfileKind::Process
        } else if self.keys {
            ProfileKind::Keys
        } else {
            ProfileKind::Other
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum File {
    Config,
    Credentials,
}

fn section_name(header: &str, file: File) -> Option<String> {
    let header = header.trim();
    match file {
        File::Credentials => Some(header.to_owned()),
        File::Config if header == "default" => Some(header.to_owned()),
        File::Config => {
            let (kind, name) = header.split_once(char::is_whitespace)?;
            (kind == "profile").then(|| name.trim().to_owned())
        }
    }
}

fn read(text: &str, file: File, sections: &mut BTreeMap<String, Section>) {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            current = header
                .split_once(']')
                .and_then(|(name, _)| section_name(name, file))
                .filter(|name| is_profile_name(name));
            if let Some(name) = &current {
                sections.entry(name.clone()).or_default();
            }
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        let (Some(name), Some((key, value))) = (&current, trimmed.split_once('=')) else {
            continue;
        };
        let Some(section) = sections.get_mut(name) else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "region" if file == File::Config && is_region(value) => {
                section.region = Some(value.to_owned());
            }
            "aws_access_key_id" => section.keys = true,
            "sso_session" | "sso_start_url" => section.single_sign_on = true,
            "role_arn" => section.role = true,
            "credential_process" => section.process = true,
            _ => {}
        }
    }
}

pub const PROFILE_NAME_MAX_BYTES: usize = 128;
pub const REGION_MIN_BYTES: usize = 5;
pub const REGION_MAX_BYTES: usize = 32;

pub fn is_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= PROFILE_NAME_MAX_BYTES
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.@:/+=,%".contains(&byte))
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
    let mut sections = BTreeMap::new();
    read(config, File::Config, &mut sections);
    read(credentials, File::Credentials, &mut sections);
    sections
        .into_iter()
        .map(|(name, section)| Profile {
            kind: section.kind(),
            region: section.region,
            name,
        })
        .collect()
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
}
