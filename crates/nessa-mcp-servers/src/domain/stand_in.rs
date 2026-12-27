use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{collections::BTreeMap, ffi::OsString, path::Path};

pub const RELAY_SUBCOMMAND: &str = "mcp-relay";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandInRefusal {
    UnknownSession,
    UnknownServer,
    ConfigurationChanged,
    Unavailable,
}

#[derive(Clone)]
pub struct ConfigurationKey([u8; 32]);
impl ConfigurationKey {
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}
impl std::fmt::Debug for ConfigurationKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConfigurationKey(..)")
    }
}

pub fn remote_configuration_digest(key: &ConfigurationKey, id: &str, url: &str) -> String {
    let mut hash = keyed(key);
    let mut field = |bytes: &[u8]| {
        hash.update(&(bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    };
    field(b"remote");
    field(id.as_bytes());
    field(url.as_bytes());
    finished(hash)
}

pub fn team_configuration_digest(key: &ConfigurationKey, connector: &str, url: &str) -> String {
    let mut hash = keyed(key);
    let mut field = |bytes: &[u8]| {
        hash.update(&(bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    };
    field(b"team");
    field(connector.as_bytes());
    field(url.as_bytes());
    finished(hash)
}

pub fn configuration_digest(
    key: &ConfigurationKey,
    command: &Path,
    args: &[String],
    environment: &BTreeMap<OsString, OsString>,
) -> String {
    let mut hash = keyed(key);
    let mut field = |bytes: &[u8]| {
        hash.update(&(bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    };
    field(command.as_os_str().as_encoded_bytes());
    field(&(args.len() as u64).to_be_bytes());
    for arg in args {
        field(arg.as_bytes());
    }
    field(&(environment.len() as u64).to_be_bytes());
    for (name, value) in environment {
        field(name.as_encoded_bytes());
        field(value.as_encoded_bytes());
    }
    finished(hash)
}

pub fn stored_revision(key: &ConfigurationKey, block: &[u8]) -> String {
    let mut hash = keyed(key);
    hash.update(block);
    finished(hash)
}

fn keyed(key: &ConfigurationKey) -> Hmac<Sha256> {
    Hmac::<Sha256>::new_from_slice(&key.0).expect("HMAC takes a key of any length")
}

fn finished(hash: Hmac<Sha256>) -> String {
    let digest: String = hash
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("hmac-sha256:{digest}")
}

pub fn relay_arguments(socket: &str, server: &str, configuration: &str) -> Vec<String> {
    vec![
        RELAY_SUBCOMMAND.into(),
        socket.into(),
        server.into(),
        configuration.into(),
    ]
}

pub fn admit(
    server: &str,
    configuration: &str,
    configured: &BTreeMap<String, String>,
) -> Result<(), StandInRefusal> {
    match configured.get(server) {
        None => Err(StandInRefusal::UnknownServer),
        Some(current) if current != configuration => Err(StandInRefusal::ConfigurationChanged),
        Some(_) => Ok(()),
    }
}

pub const MAX_TEAM_SERVER_NAME_BYTES: usize = 64;

pub const BUILT_IN_SERVER_PREFIX: &str = "nessa-";

pub fn reserved_for_built_in(name: &str) -> bool {
    name.len() >= BUILT_IN_SERVER_PREFIX.len()
        && name.as_bytes()[..BUILT_IN_SERVER_PREFIX.len()]
            .eq_ignore_ascii_case(BUILT_IN_SERVER_PREFIX.as_bytes())
}

pub fn team_server_name(display: &str, fallback: &str) -> String {
    let mut name = String::new();
    for character in display.chars() {
        let kept = character.is_ascii_alphanumeric() || character == '_';
        if kept && !(character == '_' && name.ends_with('_')) {
            name.push(character);
        } else if !kept && !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    name.truncate(MAX_TEAM_SERVER_NAME_BYTES);
    let name = name.trim_matches(|c| c == '-' || c == '_');
    if name.is_empty() || reserved_for_built_in(name) {
        fallback.to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod team_server_name_tests {
    use super::team_server_name;

    #[test]
    fn spec_conn_008_server_names_are_mcp_safe() {
        assert_eq!(team_server_name("teamtools", "cn_x"), "teamtools");
        assert_eq!(
            team_server_name("Linear Production", "cn_x"),
            "Linear-Production"
        );
        assert_eq!(team_server_name("a__b", "cn_x"), "a_b");
        assert_eq!(team_server_name("_edge_", "cn_x"), "edge");
        assert_eq!(team_server_name("Écrit", "cn_x"), "crit");
        assert_eq!(team_server_name("☃", "cn_abcdefghij"), "cn_abcdefghij");
        let long = "x".repeat(100);
        assert_eq!(team_server_name(&long, "cn_x").len(), 64);
    }

    #[test]
    fn spec_conn_008_built_in_names_are_never_taken() {
        assert_eq!(team_server_name("nessa-agents", "cn_x"), "cn_x");
        assert_eq!(team_server_name("Nessa Issues", "cn_x"), "cn_x");
        assert_eq!(team_server_name("nessa", "cn_x"), "nessa");
        assert_eq!(team_server_name("nessaish", "cn_x"), "nessaish");
    }
}
