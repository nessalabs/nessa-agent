use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Tag {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Region {
    pub name: String,
    #[serde(default)]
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
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub private_ip: Option<String>,
    pub region: Region,
    pub instance_type: InstanceType,
    #[serde(default)]
    pub ssh_key_names: Vec<String>,
    #[serde(default)]
    pub file_system_names: Vec<String>,
    #[serde(default)]
    pub file_system_mounts: Vec<FilesystemMount>,
    #[serde(default)]
    pub tags: Vec<Tag>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct Specs {
    #[serde(default)]
    pub gpus: u16,
    #[serde(default)]
    pub vcpus: u32,
    #[serde(default)]
    pub memory_gib: u32,
    #[serde(default)]
    pub storage_gib: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct InstanceType {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub gpu_description: String,
    #[serde(default)]
    pub price_cents_per_hour: Option<u32>,
    #[serde(default)]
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
    #[serde(default)]
    pub version: String,
    #[serde(default)]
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
    #[serde(default)]
    pub is_in_use: bool,
    #[serde(default)]
    pub bytes_used: Option<u64>,
}
