use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use base64::Engine;
use sha2::{Digest, Sha256};

use nessa_aws::{
    sigv4::{self, Request, Signing},
    xml::escape,
};

use super::{boot, IMAGE_TAG, PARAMETER_MISMATCH, TOKEN_TERMINATED};
use crate::{
    application::{PresignedUpload, RunnerArchives, RunnerSnapshot, SandboxError},
    domain::InstanceKey,
    infrastructure::{
        file_blobs::url_path,
        labels::{hex, DEPLOYMENT, KEY},
        runner_cli::{tree_digest, EntryKind, TreeEntry, RESTORE_SHA256, RESTORE_URL},
    },
};

pub const ACCESS_KEY: &str = "AKIAFAKEFAKEFAKEFAKE";
pub const SECRET_KEY: &str = "fake-secret-key-never-shown";
pub const REGION: &str = "us-test-1";
pub const LAUNCH_TEMPLATE: &str = "lt-0fake";
pub const ROOT_DEVICE: &str = "/dev/sda1";

pub type Tree = BTreeMap<String, Vec<u8>>;
type Params = BTreeMap<String, String>;

#[derive(Clone, Debug)]
pub struct FakeInstance {
    pub id: String,
    pub state: String,
    pub launched: u64,
    pub tags: BTreeMap<String, String>,
    pub environment: BTreeMap<String, String>,
    pub workspace: Tree,
    pub hidden_for: u32,
    pub launch: Params,
}

#[derive(Clone, Debug)]
pub struct FakeImage {
    pub id: String,
    pub name: String,
    pub deployment: Option<String>,
}

impl FakeImage {
    fn serves(&self, deployment: Option<&String>) -> bool {
        self.deployment.is_none() || self.deployment.as_ref() == deployment
    }
}

#[derive(Default)]
pub struct Ec2 {
    pub instances: Vec<FakeInstance>,
    pub tokens: BTreeMap<String, ([u8; 32], String)>,
    pub images: Vec<FakeImage>,
    pub image_root_gib: u32,
    pub made: u64,
    pub lag: u32,
    pub requests: Vec<String>,
    pub refused_signatures: u32,
    pub lose_next_change: Option<Duration>,
    pub fail_lists_after_run: bool,
    pub failing_lists: bool,
    pub forgets_tokens: bool,
    pub settles_slowly: bool,
    pub unknown_to_changes: bool,
    pub lost_runners: BTreeSet<String>,
}

#[derive(Clone)]
pub struct FakeEc2 {
    shared: Arc<Mutex<Ec2>>,
    address: SocketAddr,
}

fn tree_of(tree: &Tree) -> [u8; 32] {
    tree_digest(
        tree.iter()
            .map(|(path, bytes)| TreeEntry {
                path: path.clone().into_bytes(),
                kind: EntryKind::File,
                mode: 0o100644,
                content: Some(Sha256::digest(bytes).into()),
            })
            .collect(),
    )
}

fn failure(status: StatusCode, code: &str, message: &str) -> Response {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Response><Errors><Error><Code>{}</Code><Message>{}</Message></Error></Errors><RequestID>fake</RequestID></Response>",
        escape(code),
        escape(message)
    );
    (status, [("content-type", "text/xml")], body).into_response()
}

fn success(action: &str, inner: &str) -> Response {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{action}Response xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fake</requestId>{inner}</{action}Response>"
    );
    (StatusCode::OK, [("content-type", "text/xml")], body).into_response()
}

fn view(instance: &FakeInstance) -> String {
    let tags: String = instance
        .tags
        .iter()
        .map(|(name, value)| {
            format!(
                "<item><key>{}</key><value>{}</value></item>",
                escape(name),
                escape(value)
            )
        })
        .collect();
    format!(
        "<item><instanceId>{}</instanceId><imageId>{}</imageId>\
         <instanceState><code>0</code><name>{}</name></instanceState>\
         <launchTime>2026-12-06T00:00:{:02}.000Z</launchTime>\
         <blockDeviceMapping><item><deviceName>{ROOT_DEVICE}</deviceName></item></blockDeviceMapping>\
         <tagSet>{tags}</tagSet></item>",
        escape(&instance.id),
        escape(instance.launch.get("ImageId").map_or("", String::as_str)),
        escape(&instance.state),
        instance.launched % 60,
    )
}

fn params(body: &[u8]) -> Option<Params> {
    std::str::from_utf8(body)
        .ok()?
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((sigv4::percent_decode(name)?, sigv4::percent_decode(value)?))
        })
        .collect()
}

fn signed(headers: &HeaderMap, body: &[u8]) -> bool {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let Some(authorization) = header("authorization") else {
        return false;
    };
    let Some(names) = authorization
        .split("SignedHeaders=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
    else {
        return false;
    };
    let mut listed = Vec::new();
    for name in names.split(';') {
        match header(name) {
            Some(value) => listed.push((name, value)),
            None => return false,
        }
    }
    let required = ["host", "x-amz-date"];
    if !required
        .iter()
        .all(|name| listed.iter().any(|(listed, _)| listed == name))
    {
        return false;
    }
    let Some(amz_date) = header("x-amz-date") else {
        return false;
    };
    let expected = sigv4::authorization(
        &Signing {
            access_key: ACCESS_KEY,
            secret_key: SECRET_KEY,
            region: REGION,
            service: "ec2",
            amz_date,
        },
        &Request {
            method: "POST",
            path: "/",
            query: "",
            headers: &listed,
            payload: body,
        },
    );
    expected == authorization
}

fn unpack(environment: &BTreeMap<String, String>) -> Tree {
    let read = || {
        let path = url_path(environment.get(RESTORE_URL)?)?;
        let bytes = std::fs::read(path).ok()?;
        if &hex(&Sha256::digest(&bytes)) != environment.get(RESTORE_SHA256)? {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    };
    read().unwrap_or_default()
}

fn tags_of(params: &Params, specification: u8) -> BTreeMap<String, String> {
    let mut tags = BTreeMap::new();
    for index in 1.. {
        let prefix = format!("TagSpecification.{specification}.Tag.{index}");
        match (
            params.get(&format!("{prefix}.Key")),
            params.get(&format!("{prefix}.Value")),
        ) {
            (Some(name), Some(value)) => tags.insert(name.clone(), value.clone()),
            _ => break,
        };
    }
    tags
}

fn filters(params: &Params) -> Vec<(String, String)> {
    let mut filters = Vec::new();
    for index in 1.. {
        match (
            params.get(&format!("Filter.{index}.Name")),
            params.get(&format!("Filter.{index}.Value.1")),
        ) {
            (Some(name), Some(value)) => filters.push((name.clone(), value.clone())),
            _ => break,
        }
    }
    filters
}

impl Ec2 {
    fn run(&mut self, params: &Params) -> Response {
        let invalid = |code: &str, message: &str| failure(StatusCode::BAD_REQUEST, code, message);
        let Some(token) = params.get("ClientToken") else {
            return invalid("MissingParameter", "ClientToken");
        };
        let mut request = params.clone();
        request.remove("Action");
        request.remove("Version");
        let digest: [u8; 32] = Sha256::digest(
            request
                .iter()
                .map(|(name, value)| format!("{name}={value}\n"))
                .collect::<String>()
                .as_bytes(),
        )
        .into();
        if let Some((known, id)) = self.tokens.get(token) {
            if known != &digest {
                return invalid(
                    PARAMETER_MISMATCH,
                    "the client token was used with other parameters",
                );
            }
            return match self.instances.iter().find(|instance| &instance.id == id) {
                Some(instance) if instance.state == "terminated" => invalid(
                    TOKEN_TERMINATED,
                    "the instance of this client token is terminated",
                ),
                Some(instance) => success(
                    "RunInstances",
                    &format!("<instancesSet>{}</instancesSet>", view(instance)),
                ),
                None => invalid("InternalError", "the token names no instance"),
            };
        }
        if params
            .get("LaunchTemplate.LaunchTemplateId")
            .map(String::as_str)
            != Some(LAUNCH_TEMPLATE)
        {
            return invalid(
                "InvalidLaunchTemplateId.NotFound",
                "no such launch template",
            );
        }
        let image = params.get("ImageId").cloned().unwrap_or_default();
        let Some(image) = self.images.iter().find(|known| known.id == image) else {
            return invalid("InvalidAMIID.NotFound", "no such image");
        };
        if !image.serves(tags_of(params, 1).get(DEPLOYMENT)) {
            return failure(
                StatusCode::FORBIDDEN,
                "UnauthorizedOperation",
                "the image belongs to another deployment",
            );
        }
        if params
            .get("BlockDeviceMapping.1.DeviceName")
            .map(String::as_str)
            != Some(ROOT_DEVICE)
            || params
                .get("BlockDeviceMapping.1.Ebs.VolumeSize")
                .and_then(|size| size.parse::<u32>().ok())
                .is_none_or(|size| size < self.image_root_gib.max(1))
        {
            return invalid(
                "InvalidBlockDeviceMapping",
                "the root volume is smaller than the image's or is not the root device",
            );
        }
        let tags = tags_of(params, 1);
        let kinds = [1, 2].map(|index| {
            params
                .get(&format!("TagSpecification.{index}.ResourceType"))
                .map(String::as_str)
        });
        if kinds != [Some("instance"), Some("volume")]
            || tags != tags_of(params, 2)
            || !tags.contains_key(DEPLOYMENT)
        {
            return failure(
                StatusCode::FORBIDDEN,
                "UnauthorizedOperation",
                "the role launches only instances and volumes tagged with the deployment",
            );
        }
        let environment = params
            .get("UserData")
            .and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok())
            .and_then(|data| boot::environment(std::str::from_utf8(&data).ok()?));
        let Some(environment) = environment else {
            return invalid(
                "InvalidUserData.Malformed",
                "the user data is not a boot document",
            );
        };
        self.made += 1;
        if self.fail_lists_after_run {
            self.failing_lists = true;
        }
        let instance = FakeInstance {
            id: format!("i-{:017x}", self.made),
            state: "pending".to_owned(),
            launched: self.made,
            tags,
            workspace: unpack(&environment),
            environment,
            hidden_for: self.lag,
            launch: request,
        };
        self.tokens
            .insert(token.clone(), (digest, instance.id.clone()));
        let answer = success(
            "RunInstances",
            &format!("<instancesSet>{}</instancesSet>", view(&instance)),
        );
        self.instances.push(instance);
        answer
    }

    fn describe(&mut self, params: &Params) -> Response {
        if self.failing_lists {
            return failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "Unavailable",
                "lists are down",
            );
        }
        let filters = filters(params);
        let slow = self.settles_slowly;
        let mut shown = String::new();
        for instance in &mut self.instances {
            if instance.hidden_for > 0 {
                instance.hidden_for -= 1;
                continue;
            }
            let matches = filters
                .iter()
                .all(|(name, value)| match name.strip_prefix("tag:") {
                    Some(tag) => instance.tags.get(tag) == Some(value),
                    None => name == "tag-key" && instance.tags.contains_key(value),
                });
            if !matches {
                continue;
            }
            shown.push_str(&view(instance));
            if !slow {
                let next = match instance.state.as_str() {
                    "pending" => "running",
                    "stopping" => "stopped",
                    "shutting-down" => "terminated",
                    other => other,
                };
                instance.state = next.to_owned();
            }
        }
        success(
            "DescribeInstances",
            &format!(
                "<reservationSet><item><reservationId>r-fake</reservationId><instancesSet>{shown}</instancesSet></item></reservationSet>"
            ),
        )
    }

    fn describe_images(&self, params: &Params) -> Response {
        let filters: BTreeMap<String, String> = filters(params).into_iter().collect();
        let name = filters.get(&format!("tag:{IMAGE_TAG}"));
        let deployment = filters.get(&format!("tag:{DEPLOYMENT}"));
        let shown: String = self
            .images
            .iter()
            .filter(|image| Some(&image.name) == name)
            .filter(|image| deployment.is_none() || image.serves(deployment))
            .map(|image| {
                format!(
                    "<item><imageId>{}</imageId><imageState>available</imageState>\
                     <creationDate>2026-12-06T00:00:00.000Z</creationDate>\
                     <rootDeviceName>{ROOT_DEVICE}</rootDeviceName><blockDeviceMapping><item>\
                     <deviceName>{ROOT_DEVICE}</deviceName><ebs><volumeSize>{}</volumeSize></ebs>\
                     </item></blockDeviceMapping></item>",
                    escape(&image.id),
                    self.image_root_gib.max(1)
                )
            })
            .collect();
        success("DescribeImages", &format!("<imagesSet>{shown}</imagesSet>"))
    }

    fn change(&mut self, action: &str, params: &Params) -> Response {
        let id = params.get("InstanceId.1").cloned().unwrap_or_default();
        let known = !self.unknown_to_changes;
        let Some(instance) = self
            .instances
            .iter_mut()
            .find(|instance| known && instance.id == id)
        else {
            return failure(
                StatusCode::BAD_REQUEST,
                "InvalidInstanceID.NotFound",
                "no such instance",
            );
        };
        let wrong_state = |state: &str| {
            failure(
                StatusCode::BAD_REQUEST,
                "IncorrectInstanceState",
                &format!("the instance is {state}"),
            )
        };
        let state = instance.state.clone();
        match (action, state.as_str()) {
            ("TerminateInstances", "shutting-down" | "terminated") => {}
            ("TerminateInstances", _) => {
                instance.state = "shutting-down".to_owned();
                instance.workspace.clear();
                if self.forgets_tokens {
                    self.tokens.retain(|_, (_, known)| known != &id);
                }
            }
            ("StartInstances", "stopped") => instance.state = "pending".to_owned(),
            ("StartInstances", "pending" | "running") => {}
            ("StopInstances", "running") => instance.state = "stopping".to_owned(),
            ("StopInstances", "stopping" | "stopped") => {}
            (_, other) => return wrong_state(other),
        }
        success(action, "<instancesSet/>")
    }
}

async fn handle(
    State(shared): State<Arc<Mutex<Ec2>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let (answer, lose) = {
        let mut ec2 = shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !signed(&headers, &body) {
            ec2.refused_signatures += 1;
            return failure(
                StatusCode::UNAUTHORIZED,
                "AuthFailure",
                "the request signature does not match",
            );
        }
        let Some(params) = params(&body) else {
            return failure(
                StatusCode::BAD_REQUEST,
                "MalformedQueryString",
                "unreadable form",
            );
        };
        let action = params.get("Action").cloned().unwrap_or_default();
        ec2.requests.push(action.clone());
        let read = action.starts_with("Describe");
        let answer = match action.as_str() {
            "RunInstances" => ec2.run(&params),
            "DescribeInstances" => ec2.describe(&params),
            "DescribeImages" => ec2.describe_images(&params),
            "StartInstances" | "StopInstances" | "TerminateInstances" => {
                ec2.change(&action, &params)
            }
            _ => failure(
                StatusCode::BAD_REQUEST,
                "InvalidAction",
                "the fake has no such action",
            ),
        };
        let lose = if read {
            None
        } else {
            ec2.lose_next_change.take()
        };
        (answer, lose)
    };
    if let Some(period) = lose {
        nessa_timer::clock::sleep(period).await;
    }
    answer
}

impl FakeEc2 {
    pub async fn serve() -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Ec2::default()));
        let routes = Router::new().fallback(handle).with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            let _ = axum::serve(listener, routes).await;
        });
        Ok(Self { shared, address })
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn lock(&self) -> MutexGuard<'_, Ec2> {
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn foreign_instance(&self, tags: &[(&str, &str)]) -> String {
        let mut ec2 = self.lock();
        ec2.made += 1;
        let id = format!("i-{:017x}", ec2.made);
        let launched = ec2.made;
        ec2.instances.push(FakeInstance {
            id: id.clone(),
            state: "running".to_owned(),
            launched,
            tags: tags
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            environment: BTreeMap::new(),
            workspace: Tree::new(),
            hidden_for: 0,
            launch: Params::new(),
        });
        id
    }

    pub fn admit_image(&self, name: &str) -> String {
        self.add_image(name, None)
    }

    pub fn admit_image_of(&self, deployment: &str, name: &str) -> String {
        self.add_image(name, Some(deployment.to_owned()))
    }

    fn add_image(&self, name: &str, deployment: Option<String>) -> String {
        let mut ec2 = self.lock();
        let id = format!("ami-{:017x}", ec2.images.len() + 1);
        ec2.images.push(FakeImage {
            id: id.clone(),
            name: name.to_owned(),
            deployment,
        });
        id
    }

    fn with_running<T>(
        &self,
        key: &InstanceKey,
        read: impl FnOnce(&mut FakeInstance) -> T,
    ) -> Option<T> {
        let name = key.name();
        self.lock()
            .instances
            .iter_mut()
            .find(|instance| instance.tags.get(KEY) == Some(&name) && instance.state == "running")
            .map(read)
    }

    pub fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) -> Option<()> {
        self.with_running(key, |instance| {
            instance
                .workspace
                .insert(format!("workspace/{path}"), bytes.to_vec());
        })
    }

    pub fn workspace_digest(&self, key: &InstanceKey) -> Option<[u8; 32]> {
        self.with_running(key, |instance| tree_of(&instance.workspace))
    }

    pub fn environment(&self, key: &InstanceKey) -> Option<BTreeMap<String, String>> {
        self.with_running(key, |instance| instance.environment.clone())
    }
}

#[async_trait]
impl RunnerArchives for FakeEc2 {
    async fn archive(
        &self,
        key: &InstanceKey,
        upload: &PresignedUpload,
        max_bytes: u64,
    ) -> Result<RunnerSnapshot, SandboxError> {
        if self.lock().lost_runners.contains(&key.name()) {
            return Err(SandboxError::Unavailable(format!(
                "{key} has no runner connected"
            )));
        }
        let bytes = self
            .with_running(key, |instance| serde_json::to_vec(&instance.workspace))
            .ok_or_else(|| SandboxError::Unavailable(format!("{key} has no runner connected")))?
            .map_err(|error| SandboxError::Unavailable(error.to_string()))?;
        if bytes.len() as u64 > max_bytes {
            return Err(SandboxError::SnapshotTooLarge { max_bytes });
        }
        let path = url_path(&upload.url)
            .ok_or_else(|| SandboxError::Unavailable("the upload is not a file".to_owned()))?;
        tokio::fs::write(path, &bytes)
            .await
            .map_err(|error| SandboxError::Unavailable(format!("upload: {error}")))?;
        Ok(RunnerSnapshot {
            bytes: bytes.len() as u64,
            sha256: Sha256::digest(&bytes).into(),
        })
    }
}
