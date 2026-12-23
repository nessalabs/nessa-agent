use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use zeroize::Zeroizing;

fn none_or<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(
    from: D,
) -> Result<T, D::Error> {
    Option::deserialize(from).map(Option::unwrap_or_default)
}

fn known_or<'de, D: Deserializer<'de>, T: Default + DeserializeOwned>(
    from: D,
) -> Result<T, D::Error> {
    serde_json::Value::deserialize(from)
        .map(|value| serde_json::from_value(value).unwrap_or_default())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Tag {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Region {
    pub name: String,
    #[serde(default, deserialize_with = "known_or")]
    pub description: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum InstanceStatus {
    Booting,
    Active,
    Unhealthy,
    Terminating,
    Terminated,
    Preempted,
    #[serde(other)]
    Other,
}

impl InstanceStatus {
    pub fn is_over(self) -> bool {
        matches!(self, Self::Terminated | Self::Preempted)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Instance {
    pub id: String,
    pub status: InstanceStatus,
    #[serde(default, deserialize_with = "known_or")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "none_or")]
    pub ip: Option<String>,
    #[serde(default, deserialize_with = "none_or")]
    pub private_ip: Option<String>,
    pub region: Region,
    pub instance_type: InstanceType,
    #[serde(default, deserialize_with = "known_or")]
    pub ssh_key_names: Vec<String>,
    #[serde(default, deserialize_with = "known_or")]
    pub file_system_names: Vec<String>,
    #[serde(default, deserialize_with = "known_or")]
    pub file_system_mounts: Vec<FilesystemMount>,
    #[serde(default, deserialize_with = "none_or")]
    pub tags: Vec<Tag>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct Specs {
    #[serde(default, deserialize_with = "known_or")]
    pub gpus: Option<u16>,
    #[serde(default, deserialize_with = "known_or")]
    pub vcpus: u32,
    #[serde(default, deserialize_with = "known_or")]
    pub memory_gib: u32,
    #[serde(default, deserialize_with = "known_or")]
    pub storage_gib: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct InstanceType {
    pub name: String,
    #[serde(default, deserialize_with = "known_or")]
    pub description: String,
    #[serde(default, deserialize_with = "known_or")]
    pub gpu_description: String,
    #[serde(default, deserialize_with = "known_or")]
    pub price_cents_per_hour: Option<u32>,
    #[serde(default, deserialize_with = "known_or")]
    pub specs: Specs,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Offered {
    pub instance_type: InstanceType,
    pub regions_with_capacity_available: Vec<Region>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageChoice {
    Family(String),
    Id(String),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Image {
    pub id: String,
    pub name: String,
    pub family: String,
    #[serde(default, deserialize_with = "known_or")]
    pub version: String,
    #[serde(default, deserialize_with = "known_or")]
    pub description: String,
    pub region: Region,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FilesystemMount {
    pub mount_point: String,
    pub file_system_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Launch {
    #[serde(rename = "region_name")]
    pub region: String,
    #[serde(rename = "instance_type_name")]
    pub instance_type: String,
    #[serde(rename = "ssh_key_names")]
    pub ssh_key: [String; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_data: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub file_system_mounts: Vec<FilesystemMount>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
}

impl Launch {
    pub fn new(region: &str, instance_type: &str, ssh_key: &str) -> Self {
        Self {
            region: region.to_owned(),
            instance_type: instance_type.to_owned(),
            ssh_key: [ssh_key.to_owned()],
            name: None,
            image: None,
            user_data: None,
            file_system_mounts: Vec::new(),
            tags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct SshKey {
    pub id: String,
    pub name: String,
    pub public_key: String,
}

#[derive(Clone, Deserialize)]
pub struct SshKeyPair {
    pub id: String,
    pub name: String,
    pub public_key: String,
    pub private_key: Zeroizing<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Filesystem {
    pub id: String,
    pub name: String,
    pub mount_point: String,
    pub region: Region,
    #[serde(default, deserialize_with = "known_or")]
    pub is_in_use: Option<bool>,
    #[serde(default, deserialize_with = "known_or")]
    pub bytes_used: Option<u64>,
}
