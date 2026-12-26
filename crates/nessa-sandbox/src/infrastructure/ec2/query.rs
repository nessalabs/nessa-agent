use std::{collections::BTreeMap, fmt, sync::Arc, time::Duration};

use base64::Engine;

use nessa_aws::{
    query::{plain, unreadable, QueryApi},
    xml::Element,
    AwsCredentials,
};

pub use nessa_aws::query::CallError;

pub const API_VERSION: &str = "2016-11-15";
const SERVICE: &str = "ec2";
const MAX_PAGES: usize = 50;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instance {
    pub id: String,
    pub state: String,
    pub launched: String,
    pub tags: BTreeMap<String, String>,
}

#[derive(Clone, Eq, PartialEq)]
pub struct UserData(String);

impl UserData {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for UserData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "UserData(<{} bytes>)", self.0.len())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Launch {
    pub client_token: String,
    pub launch_template: String,
    pub launch_template_version: String,
    pub image: String,
    pub instance_type: String,
    pub subnet: Option<String>,
    pub root_device: String,
    pub disk_gib: u32,
    pub user_data: UserData,
    pub tags: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Image {
    pub id: String,
    pub root_device: String,
    pub root_gib: u32,
}

fn instance(element: &Element) -> Option<Instance> {
    let id = element.text_of("instanceId");
    let state = element.child("instanceState")?.text_of("name");
    if id.is_empty() || state.is_empty() {
        return None;
    }
    Some(Instance {
        id: id.to_owned(),
        state: state.to_owned(),
        launched: element.text_of("launchTime").to_owned(),
        tags: element
            .items("tagSet")
            .map(|tag| {
                (
                    tag.text_of("key").to_owned(),
                    tag.text_of("value").to_owned(),
                )
            })
            .collect(),
    })
}

pub struct Ec2QueryApi {
    api: QueryApi,
}

impl Ec2QueryApi {
    pub fn new(
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        Ok(Self {
            api: QueryApi::new(
                SERVICE,
                API_VERSION,
                endpoint,
                region,
                credentials,
                call_timeout,
            )?,
        })
    }

    async fn call(&self, action: &str, pairs: Vec<(String, String)>) -> Result<Element, CallError> {
        self.api.call(action, pairs).await
    }

    pub async fn run(&self, launch: &Launch) -> Result<Instance, CallError> {
        plain(&launch.client_token, "a client token")?;
        let mut pairs: Vec<(String, String)> = [
            ("ClientToken", launch.client_token.clone()),
            ("MinCount", "1".to_owned()),
            ("MaxCount", "1".to_owned()),
            (
                "LaunchTemplate.LaunchTemplateId",
                launch.launch_template.clone(),
            ),
            (
                "LaunchTemplate.Version",
                launch.launch_template_version.clone(),
            ),
            ("ImageId", launch.image.clone()),
            ("InstanceType", launch.instance_type.clone()),
            (
                "BlockDeviceMapping.1.DeviceName",
                launch.root_device.clone(),
            ),
            (
                "BlockDeviceMapping.1.Ebs.VolumeSize",
                launch.disk_gib.to_string(),
            ),
            ("BlockDeviceMapping.1.Ebs.VolumeType", "gp3".to_owned()),
            (
                "BlockDeviceMapping.1.Ebs.DeleteOnTermination",
                "true".to_owned(),
            ),
            ("BlockDeviceMapping.1.Ebs.Encrypted", "true".to_owned()),
            (
                "UserData",
                base64::engine::general_purpose::STANDARD.encode(&launch.user_data.0),
            ),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
        if let Some(subnet) = &launch.subnet {
            pairs.push(("SubnetId".to_owned(), subnet.clone()));
        }
        for (resource, kind) in ["instance", "volume"].into_iter().enumerate() {
            let specification = format!("TagSpecification.{}", resource + 1);
            pairs.push((format!("{specification}.ResourceType"), kind.to_owned()));
            for (index, (name, value)) in launch.tags.iter().enumerate() {
                let tag = format!("{specification}.Tag.{}", index + 1);
                pairs.push((format!("{tag}.Key"), name.clone()));
                pairs.push((format!("{tag}.Value"), value.clone()));
            }
        }
        let root = self.call("RunInstances", pairs).await?;
        let made = root.items("instancesSet").next().and_then(instance);
        made.ok_or_else(|| unreadable("RunInstances"))
    }

    pub async fn instances(
        &self,
        tag: &str,
        value: &str,
        carrying: &str,
    ) -> Result<Vec<Instance>, CallError> {
        let mut found = Vec::new();
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut pairs = vec![
                ("Filter.1.Name".to_owned(), format!("tag:{tag}")),
                ("Filter.1.Value.1".to_owned(), value.to_owned()),
                ("Filter.2.Name".to_owned(), "tag-key".to_owned()),
                ("Filter.2.Value.1".to_owned(), carrying.to_owned()),
                ("MaxResults".to_owned(), "1000".to_owned()),
            ];
            if let Some(token) = &next {
                pairs.push(("NextToken".to_owned(), token.clone()));
            }
            let root = self.call("DescribeInstances", pairs).await?;
            for reservation in root.items("reservationSet") {
                for element in reservation.items("instancesSet") {
                    let instance =
                        instance(element).ok_or_else(|| unreadable("DescribeInstances"))?;
                    if instance.tags.get(tag).map(String::as_str) == Some(value)
                        && instance.tags.contains_key(carrying)
                    {
                        found.push(instance);
                    }
                }
            }
            match root.text_of("nextToken") {
                "" => return Ok(found),
                token => next = Some(token.to_owned()),
            }
        }
        Err(CallError::Lost(format!(
            "the instance listing did not end within {MAX_PAGES} pages"
        )))
    }

    pub async fn images(&self, tags: &[(&str, &str)]) -> Result<Vec<Image>, CallError> {
        let mut pairs = vec![
            ("Owner.1".to_owned(), "self".to_owned()),
            ("Filter.1.Name".to_owned(), "state".to_owned()),
            ("Filter.1.Value.1".to_owned(), "available".to_owned()),
        ];
        for (index, (tag, value)) in tags.iter().enumerate() {
            let filter = format!("Filter.{}", index + 2);
            pairs.push((format!("{filter}.Name"), format!("tag:{tag}")));
            pairs.push((format!("{filter}.Value.1"), (*value).to_owned()));
        }
        let root = self.call("DescribeImages", pairs).await?;
        let mut images = Vec::new();
        for element in root.items("imagesSet") {
            let root_device = element.text_of("rootDeviceName");
            let root_gib = element
                .items("blockDeviceMapping")
                .find(|mapping| mapping.text_of("deviceName") == root_device)
                .and_then(|mapping| mapping.child("ebs")?.text_of("volumeSize").parse().ok());
            let id = element.text_of("imageId");
            let (false, false, Some(root_gib)) = (id.is_empty(), root_device.is_empty(), root_gib)
            else {
                return Err(unreadable("DescribeImages"));
            };
            images.push((
                element.text_of("creationDate").to_owned(),
                Image {
                    id: id.to_owned(),
                    root_device: root_device.to_owned(),
                    root_gib,
                },
            ));
        }
        images.sort_by(|left, right| (&left.0, &left.1.id).cmp(&(&right.0, &right.1.id)));
        Ok(images.into_iter().map(|(_, image)| image).collect())
    }

    async fn change(&self, action: &str, id: &str) -> Result<(), CallError> {
        plain(id, "an instance id")?;
        self.call(action, vec![("InstanceId.1".to_owned(), id.to_owned())])
            .await
            .map(drop)
    }

    pub async fn start(&self, id: &str) -> Result<(), CallError> {
        self.change("StartInstances", id).await
    }

    pub async fn stop(&self, id: &str) -> Result<(), CallError> {
        self.change("StopInstances", id).await
    }

    pub async fn terminate(&self, id: &str) -> Result<(), CallError> {
        self.change("TerminateInstances", id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_esbx_007_user_data_is_never_shown() {
        let data = UserData::new("NESSA_BOOTSTRAP_TOKEN=secret".to_owned());
        assert_eq!(format!("{data:?}"), "UserData(<28 bytes>)");
    }
}
