use std::{collections::BTreeMap, fmt, sync::Arc, time::Duration};

use base64::Engine;

use super::{
    credentials::{wall_ms, AwsCredentials},
    sigv4::{self, Request, Signing},
    xml::{self, Element},
};

pub const API_VERSION: &str = "2016-11-15";
const SERVICE: &str = "ec2";
const CONTENT_TYPE: &str = "application/x-www-form-urlencoded; charset=utf-8";
const MAX_PAGES: usize = 50;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    NotSent(String),
    Lost(String),
    Api {
        status: u16,
        code: String,
        message: String,
    },
}

impl CallError {
    pub fn code(&self) -> &str {
        match self {
            Self::Api { code, .. } => code,
            Self::NotSent(_) | Self::Lost(_) => "",
        }
    }
}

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

pub struct Ec2QueryApi {
    client: reqwest::Client,
    endpoint: String,
    host: String,
    region: String,
    credentials: Arc<dyn AwsCredentials>,
}

pub fn install_tls_backend() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

fn plain(text: &str, what: &str) -> Result<(), CallError> {
    let ok = !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.$".contains(&byte));
    if ok {
        Ok(())
    } else {
        Err(CallError::NotSent(format!("{text:?} is not {what}")))
    }
}

fn host_of(endpoint: &str) -> Option<&str> {
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))?;
    (!rest.is_empty() && !rest.contains(['/', '@', '?', '#'])).then_some(rest)
}

fn error_kind(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else if error.is_body() || error.is_decode() {
        "the answer was cut"
    } else if error.is_request() {
        "the request failed"
    } else {
        "the call failed"
    };
    kind.to_owned()
}

fn api_error(status: u16, body: &str) -> CallError {
    let error = xml::parse(body).and_then(|root| {
        let error = root.child("Errors")?.child("Error")?;
        Some((
            error.text_of("Code").to_owned(),
            error.text_of("Message").chars().take(200).collect(),
        ))
    });
    let (code, message) = error.unwrap_or_default();
    CallError::Api {
        status,
        code,
        message,
    }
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

fn unreadable(action: &str) -> CallError {
    CallError::Lost(format!("the {action} answer is unreadable"))
}

impl Ec2QueryApi {
    pub fn new(
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, CallError> {
        install_tls_backend();
        plain(region, "an AWS region")?;
        let endpoint = endpoint.trim_end_matches('/').to_owned();
        let host = host_of(&endpoint)
            .ok_or_else(|| CallError::NotSent(format!("{endpoint:?} is not an EC2 endpoint")))?
            .to_owned();
        let client = reqwest::Client::builder()
            .connect_timeout(call_timeout.min(Duration::from_secs(10)))
            .timeout(call_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| CallError::NotSent(format!("http client: {error}")))?;
        Ok(Self {
            client,
            endpoint,
            host,
            region: region.to_owned(),
            credentials,
        })
    }

    async fn call(
        &self,
        action: &str,
        mut pairs: Vec<(String, String)>,
    ) -> Result<Element, CallError> {
        pairs.push(("Action".to_owned(), action.to_owned()));
        pairs.push(("Version".to_owned(), API_VERSION.to_owned()));
        let body = sigv4::form(&pairs);
        let keys = self.credentials.keys().await?;
        let amz_date = sigv4::amz_date(i64::try_from(wall_ms() / 1000).unwrap_or(i64::MAX))
            .ok_or_else(|| CallError::NotSent("the clock reads no date".to_owned()))?;
        let mut headers = vec![
            ("content-type", CONTENT_TYPE),
            ("host", self.host.as_str()),
            ("x-amz-date", amz_date.as_str()),
        ];
        if let Some(token) = &keys.session_token {
            headers.push(("x-amz-security-token", token.expose()));
        }
        let authorization = sigv4::authorization(
            &Signing {
                access_key: &keys.access_key,
                secret_key: keys.secret_key.expose(),
                region: &self.region,
                service: SERVICE,
                amz_date: &amz_date,
            },
            &Request {
                method: "POST",
                path: "/",
                query: "",
                headers: &headers,
                payload: body.as_bytes(),
            },
        );
        let mut request = self
            .client
            .post(format!("{}/", self.endpoint))
            .header("authorization", authorization)
            .body(body);
        for (name, value) in headers {
            if name != "host" {
                request = request.header(name, value);
            }
        }
        let answer = request.send().await.map_err(|error| {
            tracing::debug!(call = action, "ec2 call failed: {}", error_kind(&error));
            if error.is_connect() || error.is_builder() {
                CallError::NotSent(error_kind(&error))
            } else {
                CallError::Lost(error_kind(&error))
            }
        })?;
        let status = answer.status();
        let text = answer
            .text()
            .await
            .map_err(|error| CallError::Lost(error_kind(&error)))?;
        if !status.is_success() {
            let error = api_error(status.as_u16(), &text);
            tracing::debug!(
                call = action,
                status = status.as_u16(),
                code = error.code(),
                "ec2 call"
            );
            return Err(error);
        }
        tracing::debug!(call = action, status = status.as_u16(), "ec2 call");
        xml::parse(&text).ok_or_else(|| unreadable(action))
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

    pub async fn images(&self, tag: &str, value: &str) -> Result<Vec<Image>, CallError> {
        let pairs = vec![
            ("Owner.1".to_owned(), "self".to_owned()),
            ("Filter.1.Name".to_owned(), format!("tag:{tag}")),
            ("Filter.1.Value.1".to_owned(), value.to_owned()),
            ("Filter.2.Name".to_owned(), "state".to_owned()),
            ("Filter.2.Value.1".to_owned(), "available".to_owned()),
        ];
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
    fn an_error_answer_reads_its_code() {
        let body = "<?xml version=\"1.0\"?><Response><Errors><Error>\
            <Code>IdempotentParameterMismatch</Code><Message>other parameters</Message>\
            </Error></Errors><RequestID>r</RequestID></Response>";
        assert_eq!(
            api_error(400, body),
            CallError::Api {
                status: 400,
                code: "IdempotentParameterMismatch".to_owned(),
                message: "other parameters".to_owned()
            }
        );
        assert_eq!(api_error(502, "<html>bad gateway</html>").code(), "");
    }

    #[test]
    fn an_endpoint_names_its_host() {
        assert_eq!(
            host_of("https://ec2.us-east-1.amazonaws.com"),
            Some("ec2.us-east-1.amazonaws.com")
        );
        assert_eq!(host_of("http://127.0.0.1:4010"), Some("127.0.0.1:4010"));
        assert_eq!(host_of("ec2.amazonaws.com"), None);
        assert_eq!(host_of("https://user@evil"), None);
    }

    #[test]
    fn spec_esbx_007_user_data_is_never_shown() {
        let data = UserData::new("NESSA_BOOTSTRAP_TOKEN=secret".to_owned());
        assert_eq!(format!("{data:?}"), "UserData(<28 bytes>)");
    }
}
