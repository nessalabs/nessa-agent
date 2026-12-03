//! [`Registry`] over the laptop gateway's `remote.*` methods, called as the
//! CLI's own credential.
use crate::cli::application::{Gateway, GatewayCallError};
use crate::host_client::application::{NewRemote, Registry, RegistryFailure, RemoteRow};
use serde_json::{json, Value};

pub struct LaptopRegistry<'a> {
    pub gateway: &'a mut dyn Gateway,
}

fn failure(error: GatewayCallError) -> RegistryFailure {
    match error {
        GatewayCallError::Refused { code } if code == "wrongGateway" => {
            RegistryFailure::WrongGateway
        }
        GatewayCallError::Refused { code } | GatewayCallError::Unconfirmed { code } => {
            RegistryFailure::Unavailable(format!("the laptop gateway refused: {code}"))
        }
        GatewayCallError::Transport(error) => {
            RegistryFailure::Unavailable(format!("the laptop gateway did not answer: {error}"))
        }
    }
}

fn row(value: &Value) -> Option<RemoteRow> {
    Some(RemoteRow {
        id: value["id"].as_str()?.to_owned(),
        ssh_alias: value["sshAlias"].as_str()?.to_owned(),
        gateway_id: value["gatewayId"].as_str()?.to_owned(),
        build_version: value["buildVersion"].as_str()?.to_owned(),
        local_port: u16::try_from(value["localPort"].as_u64()?).ok()?,
        added_at: value["addedAt"].as_u64()?,
    })
}

fn malformed() -> RegistryFailure {
    RegistryFailure::Unavailable("the laptop gateway answered an unknown shape".into())
}

/// A `--client` key from the laptop gateway's id: the same on every run,
/// and only the characters the host takes.
pub fn client_key(gateway_id: &str) -> String {
    let key: String = gateway_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .take(58)
        .collect();
    format!("nessa-{key}").chars().take(64).collect()
}

impl Registry for LaptopRegistry<'_> {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure> {
        let answer = self
            .gateway
            .call("remote.list", json!({}))
            .map_err(failure)?;
        answer["items"]
            .as_array()
            .ok_or_else(malformed)?
            .iter()
            .map(|item| row(item).ok_or_else(malformed))
            .collect()
    }

    fn credential(&mut self, id: &str) -> Result<String, RegistryFailure> {
        let answer = self
            .gateway
            .call("remote.credential", json!({"id": id}))
            .map_err(failure)?;
        answer["credential"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(malformed)
    }

    fn add(&mut self, remote: NewRemote) -> Result<RemoteRow, RegistryFailure> {
        let answer = self
            .gateway
            .call(
                "remote.add",
                json!({
                    "sshAlias": remote.ssh_alias,
                    "gatewayId": remote.gateway_id,
                    "buildVersion": remote.build_version,
                    "credential": remote.credential,
                }),
            )
            .map_err(failure)?;
        row(&answer).ok_or_else(malformed)
    }

    fn remove(&mut self, id: &str) -> Result<(), RegistryFailure> {
        self.gateway
            .call("remote.remove", json!({"id": id}))
            .map(|_| ())
            .map_err(failure)
    }

    fn client_key(&mut self) -> Result<String, RegistryFailure> {
        Ok(client_key(&self.gateway.identity().gateway_id))
    }
}

/// The registry when this computer's gateway could not be reached: every
/// call says why, so `host list` still lists and the rest refuse.
pub struct UnreachableRegistry(pub String);

impl Registry for UnreachableRegistry {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure> {
        Err(RegistryFailure::Unavailable(self.0.clone()))
    }
    fn credential(&mut self, _: &str) -> Result<String, RegistryFailure> {
        Err(RegistryFailure::Unavailable(self.0.clone()))
    }
    fn add(&mut self, _: NewRemote) -> Result<RemoteRow, RegistryFailure> {
        Err(RegistryFailure::Unavailable(self.0.clone()))
    }
    fn remove(&mut self, _: &str) -> Result<(), RegistryFailure> {
        Err(RegistryFailure::Unavailable(self.0.clone()))
    }
    fn client_key(&mut self) -> Result<String, RegistryFailure> {
        Err(RegistryFailure::Unavailable(self.0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_key_is_stable_and_fits_the_host() {
        let key = client_key("gw_01HXYZ.abc/def");
        assert_eq!(key, "nessa-gw-01HXYZ-abc-def");
        let long = client_key(&"g".repeat(200));
        assert!(long.len() <= 64 && long.starts_with("nessa-"));
    }
}
