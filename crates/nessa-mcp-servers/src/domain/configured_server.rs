use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub const MANAGED_SERVER_NAME: &str = "nessa";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StdioServer {
    name: String,
    command: PathBuf,
    args: Vec<String>,
}
impl StdioServer {
    pub fn new(name: impl Into<String>, command: impl Into<PathBuf>, args: Vec<String>) -> Self {
        Self {
            name: name.into(),
            command: command.into(),
            args,
        }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn command(&self) -> &Path {
        &self.command
    }
    pub fn args(&self) -> &[String] {
        &self.args
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ConfiguredMcpServer {
    server: StdioServer,
    enabled: bool,
    env: BTreeMap<String, String>,
}
impl ConfiguredMcpServer {
    pub fn new(
        server: StdioServer,
        enabled: bool,
        env: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, EnvironmentNameRepeated> {
        let env: Vec<(String, String)> = env.into_iter().collect();
        if let Some(name) = first_repeated(env.iter().map(|(name, _)| name.as_str())) {
            return Err(EnvironmentNameRepeated {
                name: name.to_owned(),
            });
        }
        Ok(Self {
            server,
            enabled,
            env: env.into_iter().collect(),
        })
    }
    pub fn server(&self) -> &StdioServer {
        &self.server
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }
    pub fn managed(&self) -> bool {
        self.server.name == MANAGED_SERVER_NAME
    }
    pub fn env_names(&self) -> Vec<String> {
        self.env.keys().cloned().collect()
    }
}
impl std::fmt::Debug for ConfiguredMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfiguredMcpServer")
            .field("server", &self.server)
            .field("enabled", &self.enabled)
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteConfigured {
    id: Uuid,
    name: String,
    url: String,
    enabled: bool,
}

impl RemoteConfigured {
    pub fn new(id: Uuid, name: impl Into<String>, url: impl Into<String>, enabled: bool) -> Self {
        Self {
            id,
            name: name.into(),
            url: url.into(),
            enabled,
        }
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredMcpServer {
    Stdio(ConfiguredMcpServer),
    Remote(RemoteConfigured),
}

impl StoredMcpServer {
    pub fn name(&self) -> &str {
        match self {
            Self::Stdio(server) => server.server().name(),
            Self::Remote(server) => server.name(),
        }
    }

    pub fn enabled(&self) -> bool {
        match self {
            Self::Stdio(server) => server.enabled(),
            Self::Remote(server) => server.enabled(),
        }
    }

    pub fn managed(&self) -> bool {
        match self {
            Self::Stdio(server) => server.managed(),
            Self::Remote(_) => false,
        }
    }

    pub fn stdio(&self) -> Option<&ConfiguredMcpServer> {
        match self {
            Self::Stdio(server) => Some(server),
            Self::Remote(_) => None,
        }
    }

    pub fn remote(&self) -> Option<&RemoteConfigured> {
        match self {
            Self::Remote(server) => Some(server),
            Self::Stdio(_) => None,
        }
    }
}

impl From<ConfiguredMcpServer> for StoredMcpServer {
    fn from(server: ConfiguredMcpServer) -> Self {
        Self::Stdio(server)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentNameRepeated {
    pub name: String,
}

fn first_repeated<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mut seen = std::collections::BTreeSet::new();
    names.into_iter().find(|name| !seen.insert(*name))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteServerSave {
    pub previous_name: Option<String>,
    pub id: Uuid,
    pub name: String,
    pub url: String,
    pub enabled: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ServerSave {
    pub previous_name: Option<String>,
    pub server: StdioServer,
    pub env: Vec<(String, Option<String>)>,
    pub enabled: bool,
}
impl std::fmt::Debug for ServerSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerSave")
            .field("previous_name", &self.previous_name)
            .field("server", &self.server)
            .field(
                "env",
                &self.env.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            )
            .field("enabled", &self.enabled)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerEdit {
    Save(ServerSave),
    SaveRemote(RemoteServerSave),
    Remove { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditRefusal {
    ReservedName,
    NotFound,
    EnvironmentValueMissing { name: String },
    EnvironmentNameRepeated { name: String },
}

impl ServerEdit {
    pub fn target(&self) -> &str {
        match self {
            Self::Save(save) => &save.server.name,
            Self::SaveRemote(save) => &save.name,
            Self::Remove { name } => name,
        }
    }

    pub fn apply(&self, stored: &[StoredMcpServer]) -> Result<Vec<StoredMcpServer>, EditRefusal> {
        let position = |name: &str| stored.iter().position(|each| each.name() == name);
        match self {
            Self::Remove { name } => {
                if name == MANAGED_SERVER_NAME {
                    return Err(EditRefusal::ReservedName);
                }
                let found = position(name).ok_or(EditRefusal::NotFound)?;
                let mut edited = stored.to_vec();
                edited.remove(found);
                Ok(edited)
            }
            Self::SaveRemote(save) => {
                if save.name == MANAGED_SERVER_NAME
                    || save.previous_name.as_deref() == Some(MANAGED_SERVER_NAME)
                {
                    return Err(EditRefusal::ReservedName);
                }
                let replaced = match &save.previous_name {
                    Some(previous) => Some(position(previous).ok_or(EditRefusal::NotFound)?),
                    None => position(&save.name),
                };
                let id = replaced
                    .and_then(|index| stored[index].remote().map(RemoteConfigured::id))
                    .unwrap_or(save.id);
                let saved = StoredMcpServer::Remote(RemoteConfigured::new(
                    id,
                    save.name.clone(),
                    save.url.clone(),
                    save.enabled,
                ));
                let mut edited = stored.to_vec();
                match replaced {
                    Some(index) => edited[index] = saved,
                    None => edited.push(saved),
                }
                Ok(edited)
            }
            Self::Save(save) => {
                if save.server.name == MANAGED_SERVER_NAME
                    || save.previous_name.as_deref() == Some(MANAGED_SERVER_NAME)
                {
                    return Err(EditRefusal::ReservedName);
                }
                let replaced = match &save.previous_name {
                    Some(previous) => Some(position(previous).ok_or(EditRefusal::NotFound)?),
                    None => position(&save.server.name),
                };
                if let Some(name) = first_repeated(save.env.iter().map(|(name, _)| name.as_str())) {
                    return Err(EditRefusal::EnvironmentNameRepeated {
                        name: name.to_owned(),
                    });
                }
                let kept = replaced
                    .map(|index| &stored[index])
                    .filter(|stored| same_launch(stored, save))
                    .and_then(|stored| stored.stdio().map(ConfiguredMcpServer::env));
                let env =
                    save.env
                        .iter()
                        .map(|(name, value)| {
                            let value = match value {
                                Some(value) => value.clone(),
                                None => kept.and_then(|kept| kept.get(name)).cloned().ok_or_else(
                                    || EditRefusal::EnvironmentValueMissing { name: name.clone() },
                                )?,
                            };
                            Ok((name.clone(), value))
                        })
                        .collect::<Result<Vec<_>, EditRefusal>>()?;
                let saved = StoredMcpServer::Stdio(
                    ConfiguredMcpServer::new(save.server.clone(), save.enabled, env).map_err(
                        |repeated| EditRefusal::EnvironmentNameRepeated {
                            name: repeated.name,
                        },
                    )?,
                );
                let mut edited = stored.to_vec();
                match replaced {
                    Some(index) => edited[index] = saved,
                    None => edited.push(saved),
                }
                Ok(edited)
            }
        }
    }
}

fn same_launch(stored: &StoredMcpServer, save: &ServerSave) -> bool {
    let Some(stored) = stored.stdio() else {
        return false;
    };
    stored.server().command().as_os_str() == save.server.command.as_os_str()
        && stored.server().args() == save.server.args
        && save.env.len() == stored.env().len()
        && save
            .env
            .iter()
            .all(|(name, value)| match stored.env().get(name) {
                Some(stored) => value.as_ref().is_none_or(|value| value == stored),
                None => false,
            })
}

#[cfg(test)]
#[path = "../../tests/mcp_servers/configured_server.rs"]
mod tests;
