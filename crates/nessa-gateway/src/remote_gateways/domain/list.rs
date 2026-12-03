use serde::{Deserialize, Serialize};

/// The most remote gateways one laptop keeps.
pub const MAX_REMOTES: usize = 64;

/// One remote gateway, as the vault keeps it. Its credential never leaves
/// the vault except through `remote.credential`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteGateway {
    pub id: String,
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub local_port: u16,
    pub added_at: u64,
    pub credential: String,
}

impl std::fmt::Debug for RemoteGateway {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RemoteGateway")
            .field("id", &self.id)
            .field("ssh_alias", &self.ssh_alias)
            .field("gateway_id", &self.gateway_id)
            .field("build_version", &self.build_version)
            .field("local_port", &self.local_port)
            .field("added_at", &self.added_at)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewRemote {
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub credential: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteRefusal {
    /// The ssh host is registered for another gateway: a reinstalled host
    /// is never silently registered again (remove it, then add it).
    WrongGateway,
    /// The gateway is registered under another ssh host name.
    AlreadyAdded,
    /// No remote gateway has that id.
    NotFound,
    /// The list is full.
    Full,
}

impl RemoteRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::WrongGateway => "wrongGateway",
            Self::AlreadyAdded => "remote_already_added",
            Self::NotFound => "remote_not_found",
            Self::Full => "remote_limit",
        }
    }
}

/// What an add or remove did, for the audit: the entry before and after,
/// never the credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteChange {
    Added(RemoteGateway),
    Updated {
        before: RemoteGateway,
        after: RemoteGateway,
    },
    Removed(RemoteGateway),
}

impl RemoteChange {
    pub fn entry(&self) -> &RemoteGateway {
        match self {
            Self::Added(entry) | Self::Updated { after: entry, .. } | Self::Removed(entry) => entry,
        }
    }
}

pub struct Added {
    pub list: RemoteList,
    pub change: RemoteChange,
}

/// The whole list, the one value the vault holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RemoteList(Vec<RemoteGateway>);

impl RemoteList {
    pub fn new(entries: Vec<RemoteGateway>) -> Self {
        Self(entries)
    }

    pub fn entries(&self) -> &[RemoteGateway] {
        &self.0
    }

    pub fn find(&self, id: &str) -> Option<&RemoteGateway> {
        self.0.iter().find(|entry| entry.id == id)
    }

    /// Register `remote`. The same host and gateway again (an update, or a
    /// re-run) keeps its id, port and time and takes the new build and
    /// credential. `id`, `port` and `now` are used only for a new entry.
    pub fn add(
        &self,
        remote: NewRemote,
        id: String,
        port: u16,
        now: u64,
    ) -> Result<Added, RemoteRefusal> {
        if let Some(before) = self
            .0
            .iter()
            .find(|entry| entry.ssh_alias == remote.ssh_alias)
        {
            if before.gateway_id != remote.gateway_id {
                return Err(RemoteRefusal::WrongGateway);
            }
            let after = RemoteGateway {
                build_version: remote.build_version,
                credential: remote.credential,
                ..before.clone()
            };
            let list = self
                .0
                .iter()
                .map(|entry| {
                    if entry.id == before.id {
                        after.clone()
                    } else {
                        entry.clone()
                    }
                })
                .collect();
            return Ok(Added {
                list: Self(list),
                change: RemoteChange::Updated {
                    before: before.clone(),
                    after,
                },
            });
        }
        if self
            .0
            .iter()
            .any(|entry| entry.gateway_id == remote.gateway_id)
        {
            return Err(RemoteRefusal::AlreadyAdded);
        }
        if self.0.len() >= MAX_REMOTES {
            return Err(RemoteRefusal::Full);
        }
        let entry = RemoteGateway {
            id,
            ssh_alias: remote.ssh_alias,
            gateway_id: remote.gateway_id,
            build_version: remote.build_version,
            local_port: port,
            added_at: now,
            credential: remote.credential,
        };
        let mut list = self.0.clone();
        list.push(entry.clone());
        Ok(Added {
            list: Self(list),
            change: RemoteChange::Added(entry),
        })
    }

    pub fn remove(&self, id: &str) -> Result<Added, RemoteRefusal> {
        let removed = self.find(id).cloned().ok_or(RemoteRefusal::NotFound)?;
        Ok(Added {
            list: Self(
                self.0
                    .iter()
                    .filter(|entry| entry.id != id)
                    .cloned()
                    .collect(),
            ),
            change: RemoteChange::Removed(removed),
        })
    }

    /// Ports already kept for other remotes, which a new one must not take.
    pub fn ports(&self) -> Vec<u16> {
        self.0.iter().map(|entry| entry.local_port).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(alias: &str, gateway: &str, credential: &str) -> NewRemote {
        NewRemote {
            ssh_alias: alias.into(),
            gateway_id: gateway.into(),
            build_version: "0.2.2".into(),
            credential: credential.into(),
        }
    }

    #[test]
    fn adding_the_same_host_and_gateway_again_keeps_its_id_and_port() {
        let first = RemoteList::default()
            .add(remote("box", "g1", "c1"), "r1".into(), 5000, 10)
            .unwrap();
        assert!(matches!(first.change, RemoteChange::Added(_)));
        let again = first
            .list
            .add(
                NewRemote {
                    build_version: "0.2.3".into(),
                    ..remote("box", "g1", "c2")
                },
                "r2".into(),
                6000,
                20,
            )
            .unwrap();
        let entry = &again.list.entries()[0];
        assert_eq!(
            (entry.id.as_str(), entry.local_port, entry.added_at),
            ("r1", 5000, 10)
        );
        assert_eq!(
            (entry.build_version.as_str(), entry.credential.as_str()),
            ("0.2.3", "c2")
        );
        assert!(matches!(again.change, RemoteChange::Updated { .. }));
    }

    #[test]
    fn a_reinstalled_host_or_a_second_name_for_one_gateway_is_refused() {
        let list = RemoteList::default()
            .add(remote("box", "g1", "c1"), "r1".into(), 5000, 10)
            .unwrap()
            .list;
        assert_eq!(
            list.add(remote("box", "g2", "c"), "r2".into(), 1, 1).err(),
            Some(RemoteRefusal::WrongGateway)
        );
        assert_eq!(
            list.add(remote("box-alias", "g1", "c"), "r2".into(), 1, 1)
                .err(),
            Some(RemoteRefusal::AlreadyAdded)
        );
    }

    #[test]
    fn removing_names_what_was_removed_and_an_unknown_id_is_refused() {
        let list = RemoteList::default()
            .add(remote("box", "g1", "c1"), "r1".into(), 5000, 10)
            .unwrap()
            .list;
        let removed = list.remove("r1").unwrap();
        assert!(removed.list.entries().is_empty());
        assert_eq!(removed.change.entry().ssh_alias, "box");
        assert_eq!(list.remove("nope").err(), Some(RemoteRefusal::NotFound));
    }

    #[test]
    fn the_list_is_bounded() {
        let mut list = RemoteList::default();
        for n in 0..MAX_REMOTES {
            list = list
                .add(
                    remote(&format!("h{n}"), &format!("g{n}"), "c"),
                    format!("r{n}"),
                    1,
                    1,
                )
                .unwrap()
                .list;
        }
        assert_eq!(
            list.add(remote("more", "gx", "c"), "rx".into(), 1, 1).err(),
            Some(RemoteRefusal::Full)
        );
    }

    #[test]
    fn debug_output_never_shows_the_credential() {
        let list = RemoteList::default()
            .add(remote("box", "g1", "secret-value"), "r1".into(), 5000, 10)
            .unwrap();
        assert!(!format!("{:?}", list.change).contains("secret-value"));
    }
}
