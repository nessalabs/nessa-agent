use super::config::{default, key};
use super::error::EnvironmentError;
use super::hosted_identity::HostedIdentity;
use super::source::EnvSource;
use super::stage::Stage;
use super::stage_port::stage_port;
use nessa_browser_sessions::served_origin::{LoopbackOrigin, PublicOrigin, ServedOrigin};
use std::{path::PathBuf, time::Duration};

const MAX_SOCKET_PATH: usize = if cfg!(target_os = "linux") { 107 } else { 103 };
const MAX_SOCKET_DIRECTORY: usize = MAX_SOCKET_PATH - "/0123456789abcdef/gateway.sock".len();

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub stage: Stage,
    pub bind_host: String,
    pub port: u16,
    pub uptime_backend: super::UptimeBackend,
    pub auth_directory: Option<PathBuf>,
    instance: Option<String>,
    endpoint_storage: Option<(PathBuf, PathBuf)>,
    namespace: Option<PathBuf>,
    socket_directory: Option<PathBuf>,
    shared_deployment: Option<SharedDeployment>,
    local_lease_ttl: Duration,
    hosted_identity: Option<HostedIdentity>,
    public_origin: Option<PublicOrigin>,
    kms_endpoint: Option<String>,
    sandbox_provider: Option<SandboxProviderConfig>,
    artifact_blobs: Option<BlobSettings>,
    cell_worker: Option<CellWorkerSettings>,
    disable_shared_docs_mirroring: bool,
    thread_machine: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellWorkerSettings {
    pub worker_id: String,
    pub shard_index: u32,
    pub shard_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxRunnerAddress {
    pub url: String,
    pub host: String,
    pub port: u16,
}

impl SandboxRunnerAddress {
    fn parse(url: String) -> Option<Self> {
        let authority = url.strip_prefix("ws://")?.split('/').next()?;
        let (host, port) = authority.rsplit_once(':')?;
        if host.is_empty() {
            return None;
        }
        Some(Self {
            host: host.to_owned(),
            port: port.parse().ok()?,
            url,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SandboxProviderConfig {
    LocalProcess {
        runner: PathBuf,
        mcp_stand_in: PathBuf,
        runner_address: Option<SandboxRunnerAddress>,
        model_egress: Option<String>,
        timing: SandboxTimingConfig,
    },
    Hosted(Box<HostedSandboxes>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostedSandboxes {
    pub compute: SandboxCompute,
    pub image: nessa_sandbox::ImageRef,
    pub blobs: BlobSettings,
    pub fake_keys: Option<FakeAwsKeys>,
    pub mcp_stand_in: PathBuf,
    pub timing: SandboxTimingConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SandboxCompute {
    Ec2(Ec2Compute),
    Boat(BoatCompute),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ec2Endpoint {
    Aws,
    Fake(String),
    Emulated(String),
}

impl Ec2Endpoint {
    pub fn url(&self) -> Option<&str> {
        match self {
            Self::Aws => None,
            Self::Fake(url) | Self::Emulated(url) => Some(url),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ec2Compute {
    pub region: String,
    pub endpoint: Ec2Endpoint,
    pub launch_template: String,
    pub launch_template_version: Option<String>,
    pub subnets: Vec<String>,
    pub instance_types: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoatCompute {
    pub endpoint: Option<String>,
    pub machine_types: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobSettings {
    pub region: String,
    pub bucket: String,
    pub prefix: String,
    pub endpoint: Option<String>,
}

impl SandboxCompute {
    pub fn faked(&self) -> bool {
        match self {
            Self::Ec2(ec2) => matches!(ec2.endpoint, Ec2Endpoint::Fake(_)),
            Self::Boat(boat) => boat.endpoint.is_some(),
        }
    }

    pub fn emulated(&self) -> bool {
        matches!(self, Self::Ec2(ec2) if matches!(ec2.endpoint, Ec2Endpoint::Emulated(_)))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct FakeAwsKeys {
    pub access_key: String,
    pub secret_key: String,
}

impl std::fmt::Debug for FakeAwsKeys {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FakeAwsKeys")
            .field("access_key", &self.access_key)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SandboxTimingConfig {
    pub idle_sleep: Option<Duration>,
    pub wake: Option<Duration>,
    pub lost_runner: Option<Duration>,
    pub sweep: Option<Duration>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SharedDeployment {
    pub database_url: String,
    pub deployment: nessa_deployment::DeploymentId,
    pub slot: nessa_deployment::SlotId,
    pub lease_ttl: std::time::Duration,
    pub relay_listen: String,
    pub relay_address: Option<nessa_deployment::RelayAddress>,
    pub identity_directory: PathBuf,
}

impl std::fmt::Debug for SharedDeployment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SharedDeployment")
            .field("deployment", &self.deployment)
            .field("slot", &self.slot)
            .field("lease_ttl", &self.lease_ttl)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeploymentDatabase {
    pub database_url: String,
    pub deployment: nessa_deployment::DeploymentId,
}

impl std::fmt::Debug for DeploymentDatabase {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeploymentDatabase")
            .field("deployment", &self.deployment)
            .finish_non_exhaustive()
    }
}

impl DeploymentDatabase {
    pub fn from_system() -> Result<Option<Self>, EnvironmentError> {
        Self::load(&super::source::SystemEnv)
    }

    pub fn load(source: &impl EnvSource) -> Result<Option<Self>, EnvironmentError> {
        deployment_database(
            source,
            "NESSA_DEPLOYMENT_DATABASE_URL needs NESSA_DEPLOYMENT_ID",
        )
    }
}

fn deployment_database(
    source: &impl EnvSource,
    incomplete: &'static str,
) -> Result<Option<DeploymentDatabase>, EnvironmentError> {
    let Some(database_url) = read_optional(source, key::DEPLOYMENT_DATABASE_URL)? else {
        return Ok(None);
    };
    let deployment =
        read_optional(source, key::DEPLOYMENT_ID)?.ok_or(EnvironmentError::Backend(incomplete))?;
    let deployment = nessa_deployment::DeploymentId::new(deployment)
        .map_err(|_| EnvironmentError::Backend("NESSA_DEPLOYMENT_ID is not a valid id"))?;
    Ok(Some(DeploymentDatabase {
        database_url,
        deployment,
    }))
}

impl Environment {
    pub fn from_system() -> Result<Self, EnvironmentError> {
        Self::load(&super::source::SystemEnv)
    }

    pub fn load(source: &impl EnvSource) -> Result<Self, EnvironmentError> {
        let stage = load_stage(source)?;
        let bind_host =
            read_optional(source, key::HOST)?.unwrap_or_else(|| default::HOST.to_string());
        if bind_host.is_empty() {
            return Err(EnvironmentError::Empty {
                variable: key::HOST,
            });
        }
        let public_origin = read_optional(source, key::PUBLIC_ORIGIN)?
            .map(|value| {
                PublicOrigin::parse(&value)
                    .map_err(|reason| EnvironmentError::InvalidPublicOrigin { value, reason })
            })
            .transpose()?;
        validate_bind_host(stage, &bind_host, public_origin.is_some())?;

        let port = match read_optional(source, key::PORT)? {
            Some(value) => parse_port(key::PORT, &value)?,
            None => stage_port(stage),
        };

        let uptime_backend = super::UptimeBackend::parse(
            stage,
            read_optional(source, key::UPTIME_BACKEND)?.as_deref(),
            read_optional(source, key::UPTIME_FIXED_MS)?.as_deref(),
        )?;
        let instance = read_optional(source, key::INSTANCE)?;
        let auth_directory = load_auth_directory(source, stage, instance.as_deref())?;
        let endpoint_storage = load_endpoint_storage(source, stage, instance.as_deref())?;
        let namespace = super::paths::namespace_directory(
            read_optional(source, key::DATA_DIR)?.as_deref(),
            read_optional(source, home_variable())?.as_deref(),
            stage.as_str(),
            instance.as_deref(),
        )?;
        let socket_directory = match read_optional(source, key::SOCKET_DIR)? {
            Some(value) if value.len() > MAX_SOCKET_DIRECTORY => {
                return Err(EnvironmentError::Backend(
                    "NESSA_SOCKET_DIR is too long for a unix socket path",
                ))
            }
            Some(value) if std::path::Path::new(&value).is_absolute() => Some(PathBuf::from(value)),
            Some(_) => {
                return Err(EnvironmentError::Backend(
                    "NESSA_SOCKET_DIR must be an absolute path",
                ))
            }
            None => None,
        };

        let shared_deployment = load_shared_deployment(source)?;
        let local_lease_ttl = load_local_lease_ttl(source)?;
        if shared_deployment.is_some() && read_optional(source, key::LOCAL_LEASE_TTL_MS)?.is_some()
        {
            return Err(EnvironmentError::Backend(
                "NESSA_LOCAL_LEASE_TTL_MS is set with NESSA_DEPLOYMENT_DATABASE_URL",
            ));
        }
        let (aws_endpoint, kms_endpoint) =
            load_aws_and_kms_endpoints(source, public_origin.is_some())?;
        let hosted_identity = super::hosted_identity::load(
            source,
            aws_endpoint.as_ref().map(LoopbackOrigin::as_str),
        )?;
        let sandbox_provider = load_sandbox_provider(source, stage, aws_endpoint.as_ref())?;
        let artifact_blobs = load_artifact_blobs(source, aws_endpoint.as_ref())?;

        Ok(Self {
            stage,
            bind_host,
            port,
            uptime_backend,
            auth_directory,
            instance,
            endpoint_storage,
            namespace,
            socket_directory,
            shared_deployment,
            local_lease_ttl,
            hosted_identity,
            public_origin,
            kms_endpoint,
            sandbox_provider,
            artifact_blobs,
            cell_worker: load_cell_worker(source)?,
            disable_shared_docs_mirroring: load_disable_shared_docs_mirroring(source)?,
            thread_machine: load_thread_machine(source)?,
        })
    }

    pub fn auth_directory_from_system() -> Result<PathBuf, EnvironmentError> {
        let source = super::source::SystemEnv;
        let stage = load_stage(&source)?;
        let instance = read_optional(&source, key::INSTANCE)?;
        load_auth_directory(&source, stage, instance.as_deref())?.ok_or(EnvironmentError::Backend(
            "set NESSA_DATA_DIR or the OS home directory (USERPROFILE on Windows, HOME on Unix) for local credentials",
        ))
    }

    pub fn log_directory_from_system() -> Result<Option<PathBuf>, EnvironmentError> {
        let source = super::source::SystemEnv;
        let stage = load_stage(&source)?;
        super::paths::log_directory(
            read_optional(&source, key::DATA_DIR)?.as_deref(),
            read_optional(&source, home_variable())?.as_deref(),
            stage.as_str(),
            read_optional(&source, key::INSTANCE)?.as_deref(),
        )
    }

    pub fn service_generation_from_system() -> Option<String> {
        read_optional(&super::source::SystemEnv, key::SERVICE_GENERATION)
            .ok()
            .flatten()
    }

    pub fn listen_addr(&self) -> String {
        format_socket_addr(&self.bind_host, self.port)
    }

    pub fn gateway_endpoint_storage(&self) -> Option<(PathBuf, PathBuf)> {
        self.endpoint_storage.clone()
    }

    pub fn namespace(&self) -> Option<&std::path::Path> {
        self.namespace.as_deref()
    }

    pub fn gateway_socket(&self) -> Option<PathBuf> {
        Some(super::paths::gateway_socket(
            self.socket_directory.as_deref()?,
            self.namespace.as_deref()?,
        ))
    }

    pub fn shared_deployment(&self) -> Option<&SharedDeployment> {
        self.shared_deployment.as_ref()
    }

    pub fn thread_machine(&self) -> bool {
        self.thread_machine
    }

    pub fn local_lease_ttl(&self) -> Duration {
        self.local_lease_ttl
    }

    pub fn public_origin(&self) -> Option<&PublicOrigin> {
        self.public_origin.as_ref()
    }

    pub fn served_origin(&self) -> ServedOrigin {
        ServedOrigin::from(self.public_origin.clone())
    }

    pub fn sandbox_provider(&self) -> Option<&SandboxProviderConfig> {
        self.sandbox_provider.as_ref()
    }

    pub fn artifact_blobs(&self) -> Option<&BlobSettings> {
        self.artifact_blobs.as_ref()
    }

    pub fn cell_worker(&self) -> Option<&CellWorkerSettings> {
        self.cell_worker.as_ref()
    }

    pub fn disable_shared_docs_mirroring(&self) -> bool {
        self.disable_shared_docs_mirroring
    }

    pub fn hosted_identity(&self) -> Option<&HostedIdentity> {
        self.hosted_identity.as_ref()
    }

    pub fn kms_endpoint(&self) -> Option<&str> {
        self.kms_endpoint.as_deref()
    }

    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }
}

fn read_trimmed(
    source: &impl EnvSource,
    name: &'static str,
) -> Result<Option<String>, EnvironmentError> {
    Ok(read_optional(source, name)?
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty()))
}

fn load_aws_and_kms_endpoints(
    source: &impl EnvSource,
    has_public_origin: bool,
) -> Result<(Option<LoopbackOrigin>, Option<String>), EnvironmentError> {
    let explicit_kms = read_trimmed(source, key::KMS_ENDPOINT)?;
    let Some(raw) = read_optional(source, key::AWS_ENDPOINT_URL)? else {
        return Ok((None, explicit_kms));
    };
    let parsed = LoopbackOrigin::parse(&raw).ok_or(EnvironmentError::Backend(
        "AWS_ENDPOINT_URL must be a loopback http or https origin with no path",
    ))?;
    if has_public_origin {
        return Err(EnvironmentError::Backend(
            "AWS_ENDPOINT_URL cannot be set with NESSA_PUBLIC_ORIGIN",
        ));
    }
    if explicit_kms.is_some() {
        return Err(EnvironmentError::Backend(
            "AWS_ENDPOINT_URL cannot be combined with NESSA_KMS_ENDPOINT",
        ));
    }
    if read_optional(source, key::EC2_ENDPOINT)?.is_some() {
        return Err(EnvironmentError::Backend(
            "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT",
        ));
    }
    if read_optional(source, key::AWS_ACCESS_KEY_ID)?.is_some()
        || read_optional(source, key::AWS_SECRET_ACCESS_KEY)?.is_some()
    {
        return Err(EnvironmentError::Backend(
            "AWS_ENDPOINT_URL cannot be combined with NESSA_AWS_ACCESS_KEY_ID or NESSA_AWS_SECRET_ACCESS_KEY",
        ));
    }
    let kms = parsed.as_str().to_owned();
    Ok((Some(parsed), Some(kms)))
}

fn load_sandbox_provider(
    source: &impl EnvSource,
    stage: Stage,
    aws_endpoint: Option<&LoopbackOrigin>,
) -> Result<Option<SandboxProviderConfig>, EnvironmentError> {
    match read_optional(source, key::SANDBOX_PROVIDER)?.as_deref() {
        None => Ok(None),
        Some("local-process") if stage != Stage::Ci => Err(EnvironmentError::Backend(
            "NESSA_SANDBOX_PROVIDER=local-process needs NESSA_STAGE=ci",
        )),
        Some("local-process") => match read_optional(source, key::SANDBOX_RUNNER)? {
            Some(runner) if std::path::Path::new(&runner).is_absolute() => {
                let runner = PathBuf::from(runner);
                let mcp_stand_in = match read_optional(source, key::SANDBOX_MCP_STAND_IN)? {
                    Some(stand_in) => PathBuf::from(stand_in),
                    None => runner.with_file_name(nessa_protocol::mcp_stand_in::PROGRAM),
                };
                if !mcp_stand_in.is_absolute() {
                    return Err(EnvironmentError::Backend(
                        "NESSA_SANDBOX_MCP_STAND_IN must be an absolute path",
                    ));
                }
                Ok(Some(SandboxProviderConfig::LocalProcess {
                    runner,
                    mcp_stand_in,
                    runner_address: read_optional(source, key::SANDBOX_RUNNER_URL)?
                        .map(|url| {
                            SandboxRunnerAddress::parse(url).ok_or(EnvironmentError::Backend(
                                "NESSA_SANDBOX_RUNNER_URL must be ws://host:port/path",
                            ))
                        })
                        .transpose()?,
                    model_egress: read_optional(source, key::MODEL_EGRESS_URL)?
                        .map(|url| {
                            nessa_deployment::EgressEndpoint::parse(&url)
                                .map(|endpoint| endpoint.to_string())
                                .ok_or(EnvironmentError::Backend(
                                    "NESSA_MODEL_EGRESS_URL must be https://host[:port]",
                                ))
                        })
                        .transpose()?,
                    timing: load_sandbox_timing(source)?,
                }))
            }
            _ => Err(EnvironmentError::Backend(
                "NESSA_SANDBOX_PROVIDER=local-process needs an absolute NESSA_SANDBOX_RUNNER",
            )),
        },
        Some(provider @ ("ec2" | "boat")) => load_hosted(source, stage, provider, aws_endpoint)
            .map(|hosted| Some(SandboxProviderConfig::Hosted(Box::new(hosted)))),
        Some(_) => Err(EnvironmentError::Backend(
            "NESSA_SANDBOX_PROVIDER must be ec2, boat or local-process",
        )),
    }
}

fn load_hosted(
    source: &impl EnvSource,
    stage: Stage,
    provider: &str,
    aws_endpoint: Option<&LoopbackOrigin>,
) -> Result<HostedSandboxes, EnvironmentError> {
    const INCOMPLETE: EnvironmentError = EnvironmentError::Backend(
        "NESSA_SANDBOX_PROVIDER=ec2 or boat needs NESSA_SANDBOX_IMAGE, NESSA_BLOB_REGION, NESSA_BLOB_BUCKET and NESSA_BLOB_PREFIX; ec2 also needs NESSA_EC2_REGION, NESSA_EC2_LAUNCH_TEMPLATE and NESSA_EC2_SUBNETS",
    );
    const FAKE: EnvironmentError =
        EnvironmentError::Backend(
            "NESSA_EC2_ENDPOINT, NESSA_BOAT_ENDPOINT, NESSA_BLOB_ENDPOINT, NESSA_SANDBOX_MCP_STAND_IN and the NESSA_AWS_ keys need NESSA_STAGE=ci, and the keys come as a pair",
        );
    const OTHER_PROVIDER: EnvironmentError = EnvironmentError::Backend(
        "the NESSA_EC2_ names go with NESSA_SANDBOX_PROVIDER=ec2 and the NESSA_BOAT_ names with boat",
    );
    const ENDPOINT_CONFLICT: EnvironmentError = EnvironmentError::Backend(
        "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT or NESSA_BLOB_ENDPOINT under NESSA_SANDBOX_PROVIDER=ec2",
    );
    const EC2_IPV6_LOOPBACK: EnvironmentError = EnvironmentError::Backend(
        "AWS_ENDPOINT_URL with NESSA_SANDBOX_PROVIDER=ec2 needs an IPv4 or hostname loopback origin (127.0.0.1 or localhost)",
    );
    let required = |name| match read_optional(source, name)? {
        Some(value) if !value.trim().is_empty() => Ok(value.trim().to_owned()),
        _ => Err(INCOMPLETE),
    };
    let list = |name| -> Result<Vec<String>, EnvironmentError> {
        Ok(read_optional(source, name)?
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect())
    };
    let fake = |name| match read_optional(source, name)? {
        Some(_) if stage != Stage::Ci => Err(FAKE),
        value => Ok(value),
    };
    let fake_keys = match (
        fake(key::AWS_ACCESS_KEY_ID)?,
        fake(key::AWS_SECRET_ACCESS_KEY)?,
    ) {
        (Some(access_key), Some(secret_key)) => Some(FakeAwsKeys {
            access_key,
            secret_key,
        }),
        (None, None) => None,
        _ => return Err(FAKE),
    };
    let mcp_stand_in = match fake(key::SANDBOX_MCP_STAND_IN)? {
        Some(path) if std::path::Path::new(&path).is_absolute() => PathBuf::from(path),
        Some(_) => {
            return Err(EnvironmentError::Backend(
                "NESSA_SANDBOX_MCP_STAND_IN must be an absolute path",
            ));
        }
        None => PathBuf::from(nessa_protocol::mcp_stand_in::IMAGE_PATH),
    };
    let blob_prefix = required(key::BLOB_PREFIX)?;
    if !blob_prefix.ends_with('/') || blob_prefix.starts_with('/') {
        return Err(EnvironmentError::Backend(
            "NESSA_BLOB_PREFIX must end in / and not start with one",
        ));
    }
    let names_of = |names: &[&'static str]| -> Result<bool, EnvironmentError> {
        for name in names {
            if read_optional(source, name)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let ec2_names = [
        key::EC2_REGION,
        key::EC2_ENDPOINT,
        key::EC2_LAUNCH_TEMPLATE,
        key::EC2_LAUNCH_TEMPLATE_VERSION,
        key::EC2_SUBNETS,
        key::EC2_INSTANCE_TYPES,
    ];
    let boat_names = [key::BOAT_ENDPOINT, key::BOAT_MACHINE_TYPES];
    let (compute, blob_endpoint) = if provider == "ec2" {
        if names_of(&boat_names)? {
            return Err(OTHER_PROVIDER);
        }
        let subnets = list(key::EC2_SUBNETS)?;
        if subnets.is_empty() {
            return Err(INCOMPLETE);
        }
        let (ec2_endpoint, blob_endpoint) = match aws_endpoint {
            Some(endpoint) => {
                if endpoint.is_ipv6() {
                    return Err(EC2_IPV6_LOOPBACK);
                }
                if read_optional(source, key::BLOB_ENDPOINT)?.is_some() {
                    return Err(ENDPOINT_CONFLICT);
                }
                (
                    Ec2Endpoint::Emulated(endpoint.as_str().to_owned()),
                    Some(endpoint.as_str().to_owned()),
                )
            }
            None => (
                fake(key::EC2_ENDPOINT)?.map_or(Ec2Endpoint::Aws, Ec2Endpoint::Fake),
                fake(key::BLOB_ENDPOINT)?,
            ),
        };
        (
            SandboxCompute::Ec2(Ec2Compute {
                region: required(key::EC2_REGION)?,
                endpoint: ec2_endpoint,
                launch_template: required(key::EC2_LAUNCH_TEMPLATE)?,
                launch_template_version: read_optional(source, key::EC2_LAUNCH_TEMPLATE_VERSION)?,
                subnets,
                instance_types: list(key::EC2_INSTANCE_TYPES)?,
            }),
            blob_endpoint,
        )
    } else {
        if names_of(&ec2_names)? {
            return Err(OTHER_PROVIDER);
        }
        (
            SandboxCompute::Boat(BoatCompute {
                endpoint: fake(key::BOAT_ENDPOINT)?,
                machine_types: list(key::BOAT_MACHINE_TYPES)?,
            }),
            fake(key::BLOB_ENDPOINT)?,
        )
    };
    Ok(HostedSandboxes {
        compute,
        image: nessa_sandbox::ImageRef::parse(&required(key::SANDBOX_IMAGE)?).ok_or(
            EnvironmentError::Backend("NESSA_SANDBOX_IMAGE must be repository@sha256:<64 hex>"),
        )?,
        blobs: BlobSettings {
            region: required(key::BLOB_REGION)?,
            bucket: required(key::BLOB_BUCKET)?,
            prefix: blob_prefix,
            endpoint: blob_endpoint,
        },
        fake_keys,
        mcp_stand_in,
        timing: load_sandbox_timing(source)?,
    })
}

fn load_sandbox_timing(source: &impl EnvSource) -> Result<SandboxTimingConfig, EnvironmentError> {
    Ok(SandboxTimingConfig {
        idle_sleep: read_millis(source, key::SANDBOX_IDLE_SLEEP_MS)?,
        wake: read_millis(source, key::SANDBOX_WAKE_MS)?,
        lost_runner: read_millis(source, key::SANDBOX_LOST_RUNNER_MS)?,
        sweep: read_millis(source, key::SANDBOX_SWEEP_MS)?,
    })
}

fn read_millis(
    source: &impl EnvSource,
    name: &'static str,
) -> Result<Option<Duration>, EnvironmentError> {
    match read_optional(source, name)? {
        None => Ok(None),
        Some(value) => match value.parse::<u64>() {
            Ok(millis) if millis > 0 => Ok(Some(Duration::from_millis(millis))),
            _ => Err(EnvironmentError::Backend(
                "a NESSA_SANDBOX_*_MS value must be a whole number of milliseconds above zero",
            )),
        },
    }
}

fn load_artifact_blobs(
    source: &impl EnvSource,
    aws_endpoint: Option<&LoopbackOrigin>,
) -> Result<Option<BlobSettings>, EnvironmentError> {
    let bucket = read_optional(source, key::ARTIFACT_BUCKET)?;
    let region = read_optional(source, key::ARTIFACT_REGION)?;
    let prefix = read_optional(source, key::ARTIFACT_PREFIX)?;
    let explicit_endpoint = read_optional(source, key::ARTIFACT_ENDPOINT)?;
    let Some(bucket) = bucket else {
        if region.is_some() || prefix.is_some() || explicit_endpoint.is_some() {
            return Err(EnvironmentError::Backend(
                "NESSA_ARTIFACT_REGION, NESSA_ARTIFACT_PREFIX and NESSA_ARTIFACT_ENDPOINT require NESSA_ARTIFACT_BUCKET",
            ));
        }
        return Ok(None);
    };
    let Some(region) = region else {
        return Err(EnvironmentError::Backend(
            "NESSA_ARTIFACT_BUCKET requires NESSA_ARTIFACT_REGION",
        ));
    };
    if explicit_endpoint.is_some() && aws_endpoint.is_some() {
        return Err(EnvironmentError::Backend(
            "AWS_ENDPOINT_URL cannot be combined with NESSA_ARTIFACT_ENDPOINT",
        ));
    }
    let endpoint =
        explicit_endpoint.or_else(|| aws_endpoint.map(|origin| origin.as_str().to_owned()));
    Ok(Some(BlobSettings {
        region,
        bucket,
        prefix: prefix.unwrap_or_default(),
        endpoint,
    }))
}

fn load_cell_worker(
    source: &impl EnvSource,
) -> Result<Option<CellWorkerSettings>, EnvironmentError> {
    let shard_count = read_optional(source, key::CELL_SHARD_COUNT)?;
    let pod_name = read_optional(source, key::WORKER_POD_NAME)?;
    match (shard_count, pod_name) {
        (None, None) => Ok(None),
        (Some(_), None) | (None, Some(_)) => Err(EnvironmentError::Backend(
            "NESSA_CELL_SHARD_COUNT and NESSA_WORKER_POD_NAME must be set together",
        )),
        (Some(count_raw), Some(worker_id)) => {
            let shard_count = count_raw.parse::<u32>().ok().filter(|&n| n > 0).ok_or(
                EnvironmentError::Backend(
                    "NESSA_CELL_SHARD_COUNT must be a positive 32-bit integer",
                ),
            )?;
            let shard_index = worker_id
                .rsplit_once('-')
                .and_then(|(_, ordinal)| ordinal.parse::<u32>().ok())
                .ok_or(EnvironmentError::Backend(
                    "NESSA_WORKER_POD_NAME must end with a StatefulSet ordinal suffix (e.g. doc-worker-0)",
                ))?;
            if shard_index >= shard_count {
                return Err(EnvironmentError::Backend(
                    "NESSA_WORKER_POD_NAME ordinal must be less than NESSA_CELL_SHARD_COUNT",
                ));
            }
            Ok(Some(CellWorkerSettings {
                worker_id,
                shard_index,
                shard_count,
            }))
        }
    }
}

fn load_disable_shared_docs_mirroring(source: &impl EnvSource) -> Result<bool, EnvironmentError> {
    match read_optional(source, key::DISABLE_SHARED_DOCS_MIRRORING)?.as_deref() {
        None => Ok(false),
        Some("yes") => Ok(true),
        Some(_) => Err(EnvironmentError::Backend(
            "NESSA_DISABLE_SHARED_DOCS_MIRRORING is yes or not set",
        )),
    }
}

fn load_thread_machine(source: &impl EnvSource) -> Result<bool, EnvironmentError> {
    match read_optional(source, key::THREAD_MACHINE)?.as_deref() {
        None => Ok(false),
        Some("yes") => Ok(true),
        Some(_) => Err(EnvironmentError::Backend(
            "NESSA_THREAD_MACHINE is yes or not set",
        )),
    }
}

fn load_local_lease_ttl(source: &impl EnvSource) -> Result<Duration, EnvironmentError> {
    match read_optional(source, key::LOCAL_LEASE_TTL_MS)? {
        None => Ok(super::namespace_lock::DEFAULT_LOCAL_LEASE_TTL),
        Some(value) => match value.parse::<u64>() {
            Ok(millis) if (100..=86_400_000).contains(&millis) => Ok(Duration::from_millis(millis)),
            _ => Err(EnvironmentError::Backend(
                "NESSA_LOCAL_LEASE_TTL_MS must be between 100 and 86400000",
            )),
        },
    }
}

fn load_shared_deployment(
    source: &impl EnvSource,
) -> Result<Option<SharedDeployment>, EnvironmentError> {
    const INCOMPLETE: &str = "NESSA_DEPLOYMENT_DATABASE_URL needs NESSA_DEPLOYMENT_ID, NESSA_REPLICA_SLOT and NESSA_WORKLOAD_IDENTITY_DIR";
    let Some(DeploymentDatabase {
        database_url,
        deployment,
    }) = deployment_database(source, INCOMPLETE)?
    else {
        for variable in [
            key::DEPLOYMENT_ID,
            key::REPLICA_SLOT,
            key::LEASE_TTL_MS,
            key::RELAY_LISTEN,
            key::RELAY_ADDRESS,
            key::WORKLOAD_IDENTITY_DIR,
        ] {
            if read_optional(source, variable)?.is_some() {
                return Err(EnvironmentError::Backend(
                    "a deployment setting is set without NESSA_DEPLOYMENT_DATABASE_URL",
                ));
            }
        }
        return Ok(None);
    };
    let required = |variable: &'static str| -> Result<String, EnvironmentError> {
        read_optional(source, variable)?.ok_or(EnvironmentError::Backend(INCOMPLETE))
    };
    let slot = nessa_deployment::SlotId::new(required(key::REPLICA_SLOT)?)
        .map_err(|_| EnvironmentError::Backend("NESSA_REPLICA_SLOT is not a valid id"))?;
    let lease_ttl = match read_optional(source, key::LEASE_TTL_MS)? {
        None => nessa_deployment::application::DEFAULT_LEASE_TTL,
        Some(value) => match value.parse::<u64>() {
            Ok(millis) if (100..=600_000).contains(&millis) => Duration::from_millis(millis),
            _ => {
                return Err(EnvironmentError::Backend(
                    "NESSA_LEASE_TTL_MS must be between 100 and 600000",
                ))
            }
        },
    };
    let relay_address = read_optional(source, key::RELAY_ADDRESS)?
        .map(nessa_deployment::RelayAddress::new)
        .transpose()
        .map_err(|_| EnvironmentError::Backend("NESSA_RELAY_ADDRESS must be host:port"))?;
    Ok(Some(SharedDeployment {
        database_url,
        deployment,
        slot,
        lease_ttl,
        relay_listen: read_optional(source, key::RELAY_LISTEN)?
            .unwrap_or_else(|| "127.0.0.1:0".to_owned()),
        relay_address,
        identity_directory: PathBuf::from(required(key::WORKLOAD_IDENTITY_DIR)?),
    }))
}

fn load_endpoint_storage(
    source: &impl EnvSource,
    stage: Stage,
    instance: Option<&str>,
) -> Result<Option<(PathBuf, PathBuf)>, EnvironmentError> {
    super::paths::endpoint_storage(
        read_optional(source, key::DATA_DIR)?.as_deref(),
        read_optional(source, home_variable())?.as_deref(),
        stage.as_str(),
        instance,
    )
}

fn load_auth_directory(
    source: &impl EnvSource,
    stage: Stage,
    instance: Option<&str>,
) -> Result<Option<PathBuf>, EnvironmentError> {
    super::paths::auth_directory(
        read_optional(source, key::DATA_DIR)?.as_deref(),
        read_optional(source, home_variable())?.as_deref(),
        stage.as_str(),
        instance,
    )
}

pub fn home_folder_from_system() -> Option<PathBuf> {
    std::env::var_os(home_variable())
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

fn home_variable() -> &'static str {
    if cfg!(windows) {
        "USERPROFILE"
    } else {
        key::HOME
    }
}

fn format_socket_addr(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn load_stage(source: &impl EnvSource) -> Result<Stage, EnvironmentError> {
    match read_optional(source, key::STAGE)? {
        Some(value) => Stage::parse(&value).map_err(EnvironmentError::InvalidStage),
        None => Ok(default_stage()),
    }
}

fn default_stage() -> Stage {
    if cfg!(debug_assertions) {
        Stage::Dev
    } else {
        Stage::Prod
    }
}

pub(super) fn read_optional(
    source: &impl EnvSource,
    key: &'static str,
) -> Result<Option<String>, EnvironmentError> {
    source.get(key).map_err(|source| EnvironmentError::Read {
        variable: key,
        source,
    })
}

fn parse_port(variable: &'static str, value: &str) -> Result<u16, EnvironmentError> {
    value
        .parse::<u16>()
        .map_err(|_| EnvironmentError::InvalidPort {
            variable,
            value: value.to_string(),
        })
}

fn validate_bind_host(
    stage: Stage,
    bind_host: &str,
    public_origin: bool,
) -> Result<(), EnvironmentError> {
    if public_origin || is_loopback(bind_host) {
        return Ok(());
    }

    Err(EnvironmentError::InsecureBind {
        bind_host: bind_host.to_string(),
        stage,
    })
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "::1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::{MockEnv, HOST, PORT, STAGE};

    #[test]
    fn spec_dadm_002_administration_needs_only_the_database_and_the_deployment_id() {
        let source = MockEnv::new()
            .set(key::DEPLOYMENT_DATABASE_URL, "postgres://cell/nessa")
            .set(key::DEPLOYMENT_ID, "team-a");
        let settings = DeploymentDatabase::load(&source)
            .expect("the two settings are enough")
            .expect("a deployment is named");
        assert_eq!(settings.database_url, "postgres://cell/nessa");
        assert_eq!(settings.deployment.as_str(), "team-a");
        assert!(!format!("{settings:?}").contains("postgres://"));
        assert_eq!(
            Environment::load(&source).err(),
            Some(EnvironmentError::Backend(
                "NESSA_DEPLOYMENT_DATABASE_URL needs NESSA_DEPLOYMENT_ID, NESSA_REPLICA_SLOT and NESSA_WORKLOAD_IDENTITY_DIR"
            ))
        );
        assert_eq!(DeploymentDatabase::load(&MockEnv::new()), Ok(None));
        assert_eq!(
            DeploymentDatabase::load(
                &MockEnv::new().set(key::DEPLOYMENT_DATABASE_URL, "postgres://cell/nessa")
            ),
            Err(EnvironmentError::Backend(
                "NESSA_DEPLOYMENT_DATABASE_URL needs NESSA_DEPLOYMENT_ID"
            ))
        );
        let replica = source
            .set(key::REPLICA_SLOT, "a")
            .set(key::WORKLOAD_IDENTITY_DIR, "/run/nessa/workload");
        let serving = Environment::load(&replica).expect("a replica's settings");
        let shared = serving.shared_deployment().expect("shared");
        assert_eq!(shared.database_url, settings.database_url);
        assert_eq!(shared.deployment, settings.deployment);
    }

    #[test]
    fn spec_threadkey_003_only_a_machine_of_a_thread_says_that_it_is_one() {
        let says = |value: &str| Environment::load(&MockEnv::new().set(key::THREAD_MACHINE, value));
        assert!(!Environment::load(&MockEnv::new()).unwrap().thread_machine());
        assert!(says("yes").unwrap().thread_machine());
        assert!(says("no").is_err());
    }

    #[test]
    fn the_local_lease_lasts_an_hour_unless_a_setting_names_another_length() {
        let default = Environment::load(&MockEnv::new()).expect("defaults");
        assert_eq!(default.local_lease_ttl(), Duration::from_secs(3600));
        let short = Environment::load(&MockEnv::new().set(key::LOCAL_LEASE_TTL_MS, "250"))
            .expect("a short lease");
        assert_eq!(short.local_lease_ttl(), Duration::from_millis(250));
        let replica = MockEnv::new()
            .set(key::DEPLOYMENT_DATABASE_URL, "postgres://cell/nessa")
            .set(key::DEPLOYMENT_ID, "team-a")
            .set(key::REPLICA_SLOT, "a")
            .set(key::WORKLOAD_IDENTITY_DIR, "/run/nessa/workload")
            .set(key::LOCAL_LEASE_TTL_MS, "250");
        assert_eq!(
            Environment::load(&replica).err(),
            Some(EnvironmentError::Backend(
                "NESSA_LOCAL_LEASE_TTL_MS is set with NESSA_DEPLOYMENT_DATABASE_URL"
            ))
        );
        for refused in ["0", "99", "86400001", "soon"] {
            assert_eq!(
                Environment::load(&MockEnv::new().set(key::LOCAL_LEASE_TTL_MS, refused)).err(),
                Some(EnvironmentError::Backend(
                    "NESSA_LOCAL_LEASE_TTL_MS must be between 100 and 86400000"
                )),
                "{refused}"
            );
        }
    }

    #[test]
    fn dev_stage_defaults_when_env_unset() {
        let config = Environment::load(&MockEnv::new()).expect("defaults");
        let expected = if cfg!(debug_assertions) {
            Stage::Dev
        } else {
            Stage::Prod
        };
        assert_eq!(config.stage, expected);
        assert_eq!(config.bind_host, "127.0.0.1");
        assert_eq!(config.port, stage_port(expected));
    }

    #[test]
    fn explicit_stage_overrides_the_build_profile_default() {
        for (value, expected) in [("dev", Stage::Dev), ("prod", Stage::Prod)] {
            let config = Environment::load(&MockEnv::new().set(STAGE, value)).expect("stage");
            assert_eq!(config.stage, expected);
        }
    }

    #[test]
    fn stage_chooses_the_port_and_prod_keeps_the_product_one() {
        for (stage, expected) in [("dev", 7421), ("ci", 7420), ("alpha", 7420), ("prod", 7420)] {
            let config = Environment::load(&MockEnv::new().set(STAGE, stage)).expect("stage");
            assert_eq!(config.port, expected, "stage {stage}");
        }
    }

    #[test]
    fn explicit_port_overrides_the_stage_default() {
        for stage in ["dev", "prod"] {
            let config = Environment::load(&MockEnv::new().set(STAGE, stage).set(PORT, "9999"))
                .expect("explicit port");
            assert_eq!(config.port, 9999, "stage {stage}");
        }
    }

    #[test]
    fn reads_explicit_env() {
        let config = Environment::load(
            &MockEnv::new()
                .set(STAGE, "alpha")
                .set(HOST, "127.0.0.1")
                .set(PORT, "8080"),
        )
        .expect("explicit env");
        assert_eq!(config.stage, Stage::Alpha);
        assert_eq!(config.port, 8080);
    }

    #[test]
    fn a_sandbox_provider_is_read_only_where_this_build_can_serve_it() {
        use key::{SANDBOX_PROVIDER, SANDBOX_RUNNER};
        assert_eq!(
            Environment::load(&MockEnv::new())
                .unwrap()
                .sandbox_provider(),
            None
        );
        let runner = std::env::temp_dir().join("runner");
        let local = MockEnv::new()
            .set(STAGE, "ci")
            .set(SANDBOX_PROVIDER, "local-process")
            .set(SANDBOX_RUNNER, runner.to_str().unwrap());
        assert_eq!(
            Environment::load(&local).unwrap().sandbox_provider(),
            Some(&SandboxProviderConfig::LocalProcess {
                runner: runner.clone(),
                mcp_stand_in: runner.with_file_name("nessa-mcp-stand-in"),
                runner_address: None,
                model_egress: None,
                timing: SandboxTimingConfig::default(),
            })
        );
        assert_eq!(
            Environment::load(&local.clone().set(
                key::SANDBOX_RUNNER_URL,
                "ws://127.0.0.1:9/v1/sandbox-runner"
            ))
            .unwrap()
            .sandbox_provider(),
            Some(&SandboxProviderConfig::LocalProcess {
                runner: runner.clone(),
                mcp_stand_in: runner.with_file_name("nessa-mcp-stand-in"),
                runner_address: Some(SandboxRunnerAddress {
                    url: "ws://127.0.0.1:9/v1/sandbox-runner".to_owned(),
                    host: "127.0.0.1".to_owned(),
                    port: 9,
                }),
                model_egress: None,
                timing: SandboxTimingConfig::default(),
            })
        );
        assert_eq!(
            Environment::load(
                &local
                    .clone()
                    .set(key::MODEL_EGRESS_URL, "https://10.99.0.1:7481/")
            )
            .unwrap()
            .sandbox_provider(),
            Some(&SandboxProviderConfig::LocalProcess {
                runner: runner.clone(),
                mcp_stand_in: runner.with_file_name("nessa-mcp-stand-in"),
                runner_address: None,
                model_egress: Some("https://10.99.0.1:7481".to_owned()),
                timing: SandboxTimingConfig::default(),
            })
        );
        let timed = local
            .clone()
            .set(key::SANDBOX_IDLE_SLEEP_MS, "2000")
            .set(key::SANDBOX_WAKE_MS, "3000")
            .set(key::SANDBOX_LOST_RUNNER_MS, "4000")
            .set(key::SANDBOX_SWEEP_MS, "500");
        assert_eq!(
            Environment::load(&timed).unwrap().sandbox_provider(),
            Some(&SandboxProviderConfig::LocalProcess {
                runner: runner.clone(),
                mcp_stand_in: runner.with_file_name("nessa-mcp-stand-in"),
                runner_address: None,
                model_egress: None,
                timing: SandboxTimingConfig {
                    idle_sleep: Some(Duration::from_millis(2000)),
                    wake: Some(Duration::from_millis(3000)),
                    lost_runner: Some(Duration::from_millis(4000)),
                    sweep: Some(Duration::from_millis(500)),
                },
            })
        );
        for refused in [
            local.clone().set(key::SANDBOX_IDLE_SLEEP_MS, "0"),
            local.clone().set(key::SANDBOX_WAKE_MS, "soon"),
            local
                .clone()
                .set(key::SANDBOX_RUNNER_URL, "https://team.test/runner"),
            local
                .clone()
                .set(key::SANDBOX_RUNNER_URL, "ws://team.test/runner"),
            local.clone().set(key::SANDBOX_RUNNER_URL, "ws://:9/runner"),
            local.clone().set(key::SANDBOX_MCP_STAND_IN, "stand-in"),
            local
                .clone()
                .set(key::MODEL_EGRESS_URL, "http://10.99.0.1:7481"),
            local
                .clone()
                .set(key::MODEL_EGRESS_URL, "https://10.99.0.1:0"),
            local
                .clone()
                .set(key::MODEL_EGRESS_URL, "https://user@10.99.0.1:7481"),
            MockEnv::new()
                .set(STAGE, "alpha")
                .set(SANDBOX_PROVIDER, "local-process")
                .set(SANDBOX_RUNNER, "/opt/runner"),
            MockEnv::new()
                .set(STAGE, "ci")
                .set(SANDBOX_PROVIDER, "local-process"),
            MockEnv::new()
                .set(STAGE, "ci")
                .set(SANDBOX_PROVIDER, "local-process")
                .set(SANDBOX_RUNNER, "runner"),
            MockEnv::new().set(STAGE, "ci").set(SANDBOX_PROVIDER, "fly"),
            MockEnv::new()
                .set(STAGE, "ci")
                .set(SANDBOX_PROVIDER, "docker"),
        ] {
            assert!(Environment::load(&refused).is_err());
        }
    }

    #[test]
    fn spec_hcmp_001_the_ec2_provider_reads_its_launch_and_blob_settings() {
        let cell = || {
            MockEnv::new()
                .set(STAGE, "alpha")
                .set(key::SANDBOX_PROVIDER, "ec2")
                .set(key::EC2_REGION, "us-east-1")
                .set(key::EC2_LAUNCH_TEMPLATE, "lt-1")
                .set(key::EC2_SUBNETS, "subnet-a, subnet-b")
                .set(
                    key::SANDBOX_IMAGE,
                    format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
                )
                .set(key::BLOB_REGION, "us-east-1")
                .set(key::BLOB_BUCKET, "blobs")
                .set(key::BLOB_PREFIX, "d_acme/")
        };
        assert_eq!(
            Environment::load(&cell().set(key::EC2_INSTANCE_TYPES, "t4g.small"))
                .unwrap()
                .sandbox_provider(),
            Some(&SandboxProviderConfig::Hosted(Box::new(HostedSandboxes {
                compute: SandboxCompute::Ec2(Ec2Compute {
                    region: "us-east-1".to_owned(),
                    endpoint: Ec2Endpoint::Aws,
                    launch_template: "lt-1".to_owned(),
                    launch_template_version: None,
                    subnets: vec!["subnet-a".to_owned(), "subnet-b".to_owned()],
                    instance_types: vec!["t4g.small".to_owned()],
                }),
                image: image(),
                blobs: blobs(),
                fake_keys: None,
                mcp_stand_in: PathBuf::from(nessa_protocol::mcp_stand_in::IMAGE_PATH),
                timing: SandboxTimingConfig::default(),
            })))
        );
        for refused in [
            cell().set(key::EC2_SUBNETS, " , "),
            cell().set(key::BLOB_PREFIX, "d_acme"),
            cell().set(key::BLOB_PREFIX, "/d_acme/"),
            cell().set(key::EC2_REGION, " "),
            cell().set(key::BLOB_REGION, ""),
            cell().set(key::BOAT_MACHINE_TYPES, "small"),
            cell().set(key::SANDBOX_IMAGE, "nessa/sandbox@sha256:00"),
            cell().set(key::SANDBOX_IMAGE, "nessa/sandbox:latest"),
            cell().set(key::EC2_ENDPOINT, "http://127.0.0.1:1"),
            cell().set(key::BLOB_ENDPOINT, "http://127.0.0.1:1"),
            cell().set(key::AWS_ACCESS_KEY_ID, "AKIA"),
            cell()
                .set(STAGE, "ci")
                .set(key::AWS_SECRET_ACCESS_KEY, "secret"),
        ] {
            assert!(Environment::load(&refused).is_err());
        }
        assert!(Environment::load(
            &cell()
                .set(STAGE, "ci")
                .set(key::EC2_ENDPOINT, "http://127.0.0.1:1")
                .set(key::BLOB_ENDPOINT, "http://127.0.0.1:1")
        )
        .is_ok());
    }

    fn image() -> nessa_sandbox::ImageRef {
        nessa_sandbox::ImageRef {
            repository: "nessa/sandbox".to_owned(),
            digest: [0xab; 32],
        }
    }

    fn blobs() -> BlobSettings {
        BlobSettings {
            region: "us-east-1".to_owned(),
            bucket: "blobs".to_owned(),
            prefix: "d_acme/".to_owned(),
            endpoint: None,
        }
    }

    #[test]
    fn spec_bsbx_011_the_boat_provider_reads_its_machine_types_and_blob_settings() {
        let cell = || {
            MockEnv::new()
                .set(STAGE, "alpha")
                .set(key::SANDBOX_PROVIDER, "boat")
                .set(
                    key::SANDBOX_IMAGE,
                    format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
                )
                .set(key::BLOB_REGION, "us-east-1")
                .set(key::BLOB_BUCKET, "blobs")
                .set(key::BLOB_PREFIX, "d_acme/")
        };
        assert_eq!(
            Environment::load(&cell().set(key::BOAT_MACHINE_TYPES, "small, large"))
                .unwrap()
                .sandbox_provider(),
            Some(&SandboxProviderConfig::Hosted(Box::new(HostedSandboxes {
                compute: SandboxCompute::Boat(BoatCompute {
                    endpoint: None,
                    machine_types: vec!["small".to_owned(), "large".to_owned()],
                }),
                image: image(),
                blobs: blobs(),
                fake_keys: None,
                mcp_stand_in: PathBuf::from(nessa_protocol::mcp_stand_in::IMAGE_PATH),
                timing: SandboxTimingConfig::default(),
            })))
        );
        for refused in [
            cell().set(key::BLOB_REGION, " "),
            cell().set(key::SANDBOX_IMAGE, "nessa/sandbox:latest"),
            cell().set(key::BOAT_ENDPOINT, "http://127.0.0.1:1"),
            cell().set(key::EC2_SUBNETS, "subnet-a"),
            cell().set(key::EC2_REGION, "us-east-1"),
            cell().set(key::SANDBOX_MCP_STAND_IN, "/opt/stand-in"),
            cell()
                .set(STAGE, "ci")
                .set(key::SANDBOX_MCP_STAND_IN, "stand-in"),
        ] {
            assert!(Environment::load(&refused).is_err());
        }
        let stand_in = std::env::temp_dir().join("nessa-mcp-stand-in");
        let faked = Environment::load(
            &cell()
                .set(STAGE, "ci")
                .set(key::BOAT_ENDPOINT, "http://127.0.0.1:1")
                .set(key::BLOB_ENDPOINT, "http://127.0.0.1:1")
                .set(key::SANDBOX_MCP_STAND_IN, stand_in.to_string_lossy()),
        )
        .unwrap();
        let Some(SandboxProviderConfig::Hosted(hosted)) = faked.sandbox_provider() else {
            panic!("a faked Boat cell is hosted");
        };
        assert_eq!(hosted.mcp_stand_in, stand_in);
    }

    #[test]
    fn aws_endpoint_url_routes_ec2_and_s3_refuses_conflicts_and_leaves_boat_alone() {
        let ec2_cell = || {
            MockEnv::new()
                .set(STAGE, "prod")
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566/")
                .set(key::SANDBOX_PROVIDER, "ec2")
                .set(key::EC2_REGION, "us-east-1")
                .set(key::EC2_LAUNCH_TEMPLATE, "lt-12345678")
                .set(key::EC2_SUBNETS, "subnet-a,subnet-b")
                .set(
                    key::SANDBOX_IMAGE,
                    format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
                )
                .set(key::BLOB_REGION, "us-east-1")
                .set(key::BLOB_BUCKET, "blobs")
                .set(key::BLOB_PREFIX, "d_acme/")
        };
        let loaded = Environment::load(&ec2_cell()).unwrap();
        assert_eq!(loaded.kms_endpoint(), Some("http://127.0.0.1:4566"));
        let Some(SandboxProviderConfig::Hosted(hosted)) = loaded.sandbox_provider() else {
            panic!("ec2 is hosted");
        };
        assert!(!hosted.compute.faked());
        assert!(hosted.compute.emulated());
        let SandboxCompute::Ec2(ec2) = &hosted.compute else {
            panic!("compute is ec2");
        };
        assert_eq!(
            ec2.endpoint,
            Ec2Endpoint::Emulated("http://127.0.0.1:4566".to_owned())
        );
        assert_eq!(
            hosted.blobs.endpoint.as_deref(),
            Some("http://127.0.0.1:4566")
        );

        let kms_only =
            Environment::load(&MockEnv::new().set(key::KMS_ENDPOINT, "  http://127.0.0.1:4567  "))
                .unwrap();
        assert_eq!(kms_only.kms_endpoint(), Some("http://127.0.0.1:4567"));

        let blank_kms = Environment::load(
            &MockEnv::new()
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
                .set(key::KMS_ENDPOINT, "   "),
        )
        .unwrap();
        assert_eq!(blank_kms.kms_endpoint(), Some("http://127.0.0.1:4566"));

        for (conflict, expected) in [
            (
                ec2_cell().set(key::KMS_ENDPOINT, "http://127.0.0.1:4567"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_KMS_ENDPOINT",
            ),
            (
                ec2_cell().set(key::EC2_ENDPOINT, "http://127.0.0.1:4567"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT",
            ),
            (
                ec2_cell().set(key::EC2_ENDPOINT, "   "),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT",
            ),
            (
                MockEnv::new()
                    .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
                    .set(key::EC2_ENDPOINT, "http://127.0.0.1:4567"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT",
            ),
            (
                ec2_cell().set(key::BLOB_ENDPOINT, "http://127.0.0.1:4567"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT or NESSA_BLOB_ENDPOINT under NESSA_SANDBOX_PROVIDER=ec2",
            ),
            (
                ec2_cell().set(key::BLOB_ENDPOINT, "   "),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT or NESSA_BLOB_ENDPOINT under NESSA_SANDBOX_PROVIDER=ec2",
            ),
            (
                ec2_cell()
                    .set(STAGE, "ci")
                    .set(key::BLOB_ENDPOINT, "http://127.0.0.1:4567"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_EC2_ENDPOINT or NESSA_BLOB_ENDPOINT under NESSA_SANDBOX_PROVIDER=ec2",
            ),
            (
                ec2_cell()
                    .set(STAGE, "ci")
                    .set(key::AWS_ACCESS_KEY_ID, "fake")
                    .set(key::AWS_SECRET_ACCESS_KEY, "secret"),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_AWS_ACCESS_KEY_ID or NESSA_AWS_SECRET_ACCESS_KEY",
            ),
            (
                ec2_cell()
                    .set(STAGE, "ci")
                    .set(key::AWS_ACCESS_KEY_ID, "   ")
                    .set(key::AWS_SECRET_ACCESS_KEY, "   "),
                "AWS_ENDPOINT_URL cannot be combined with NESSA_AWS_ACCESS_KEY_ID or NESSA_AWS_SECRET_ACCESS_KEY",
            ),
            (
                ec2_cell().set(key::PUBLIC_ORIGIN, "https://team.example.com"),
                "AWS_ENDPOINT_URL cannot be set with NESSA_PUBLIC_ORIGIN",
            ),
            (
                ec2_cell().set(key::AWS_ENDPOINT_URL, "http://[::1]:4566"),
                "AWS_ENDPOINT_URL with NESSA_SANDBOX_PROVIDER=ec2 needs an IPv4 or hostname loopback origin (127.0.0.1 or localhost)",
            ),
        ] {
            let err = Environment::load(&conflict).unwrap_err();
            assert_eq!(err, EnvironmentError::Backend(expected));
        }

        let boat = Environment::load(
            &MockEnv::new()
                .set(STAGE, "ci")
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
                .set(key::SANDBOX_PROVIDER, "boat")
                .set(key::BOAT_ENDPOINT, "http://127.0.0.1:8080")
                .set(key::BLOB_ENDPOINT, "http://127.0.0.1:9000")
                .set(
                    key::SANDBOX_IMAGE,
                    format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
                )
                .set(key::BLOB_REGION, "auto")
                .set(key::BLOB_BUCKET, "blobs")
                .set(key::BLOB_PREFIX, "d_acme/"),
        )
        .unwrap();
        let Some(SandboxProviderConfig::Hosted(boat_hosted)) = boat.sandbox_provider() else {
            panic!("boat is hosted");
        };
        assert!(boat_hosted.compute.faked());
        let SandboxCompute::Boat(boat_compute) = &boat_hosted.compute else {
            panic!("compute is boat");
        };
        assert_eq!(
            boat_compute.endpoint.as_deref(),
            Some("http://127.0.0.1:8080")
        );
        assert_eq!(
            boat_hosted.blobs.endpoint.as_deref(),
            Some("http://127.0.0.1:9000")
        );
    }

    #[test]
    fn alpha_configuration_uses_local_auth() {
        let config = Environment::load(&MockEnv::new().set(STAGE, "alpha")).unwrap();
        assert_eq!(config.stage, Stage::Alpha);
    }

    #[test]
    fn rejects_invalid_port() {
        let error = Environment::load(&MockEnv::new().set(PORT, "not-a-port")).unwrap_err();
        assert!(matches!(error, EnvironmentError::InvalidPort { .. }));
    }

    #[test]
    fn alpha_rejects_remote_bind_without_override() {
        let error = Environment::load(&MockEnv::new().set(STAGE, "alpha").set(HOST, "0.0.0.0"))
            .unwrap_err();
        assert!(matches!(error, EnvironmentError::InsecureBind { .. }));
    }

    #[test]
    fn rejects_localhost_hostname_bind() {
        let error = Environment::load(&MockEnv::new().set(HOST, "localhost")).unwrap_err();
        assert!(matches!(error, EnvironmentError::InsecureBind { .. }));
    }

    #[test]
    fn dev_rejects_non_loopback_bind() {
        let error = Environment::load(&MockEnv::new().set(HOST, "0.0.0.0")).unwrap_err();
        assert!(matches!(error, EnvironmentError::InsecureBind { .. }));
    }

    #[cfg(unix)]
    #[test]
    fn socket_directory_must_be_absolute_and_names_a_socket_per_namespace() {
        let error =
            Environment::load(&MockEnv::new().set("NESSA_SOCKET_DIR", "relative")).unwrap_err();
        assert!(matches!(error, EnvironmentError::Backend(_)));
        let without = Environment::load(&MockEnv::new().set("NESSA_DATA_DIR", "/data")).unwrap();
        assert_eq!(without.gateway_socket(), None);
        let config = Environment::load(
            &MockEnv::new()
                .set("NESSA_DATA_DIR", "/data")
                .set(STAGE, "prod")
                .set("NESSA_SOCKET_DIR", "/run/user/1/nessa"),
        )
        .unwrap();
        assert_eq!(config.namespace(), Some(std::path::Path::new("/data")));
        let socket = config.gateway_socket().unwrap();
        assert!(socket.starts_with("/run/user/1/nessa"));
        assert!(socket.ends_with("gateway.sock"));
        let long = format!("/{}", "d".repeat(MAX_SOCKET_DIRECTORY));
        let error = Environment::load(&MockEnv::new().set("NESSA_SOCKET_DIR", &long)).unwrap_err();
        assert!(matches!(error, EnvironmentError::Backend(_)));
        let fits = format!("/{}", "d".repeat(MAX_SOCKET_DIRECTORY - 1));
        let config = Environment::load(
            &MockEnv::new()
                .set("NESSA_DATA_DIR", "/data")
                .set(STAGE, "prod")
                .set("NESSA_SOCKET_DIR", &fits),
        )
        .unwrap();
        assert!(config.gateway_socket().unwrap().as_os_str().len() <= MAX_SOCKET_PATH);
    }

    #[test]
    fn formats_ipv6_loopback_listen_addr() {
        let config = Environment::load(&MockEnv::new().set(HOST, "::1")).expect("ipv6");
        assert_eq!(config.listen_addr(), "[::1]:7421");
    }

    #[test]
    fn endpoint_publication_uses_the_resolved_auth_namespace() {
        let directory = tempfile::tempdir().expect("temporary data root");
        let data_root = directory.path().to_path_buf();
        let config = Environment::load(
            &MockEnv::new()
                .set("NESSA_DATA_DIR", data_root.to_string_lossy().into_owned())
                .set(STAGE, "ci")
                .set("NESSA_INSTANCE", "worker-7"),
        )
        .unwrap();
        let (resolved_root, relative_namespace) = config.gateway_endpoint_storage().unwrap();
        assert_eq!(resolved_root, data_root);
        assert_eq!(
            relative_namespace,
            PathBuf::from("ci")
                .join("instances")
                .join("worker-7")
                .join("logs")
        );
    }

    #[test]
    fn artifact_blobs_defaults_to_none_and_parses_s3_settings() {
        let none = Environment::load(&MockEnv::new()).unwrap();
        assert_eq!(none.artifact_blobs(), None);

        let configured = Environment::load(
            &MockEnv::new()
                .set(key::ARTIFACT_BUCKET, "nessa-cell-01")
                .set(key::ARTIFACT_REGION, "us-east-1")
                .set(key::ARTIFACT_PREFIX, "/cell-blobs/")
                .set(key::ARTIFACT_ENDPOINT, "http://127.0.0.1:4566"),
        )
        .unwrap();
        assert_eq!(
            configured.artifact_blobs(),
            Some(&BlobSettings {
                region: "us-east-1".to_owned(),
                bucket: "nessa-cell-01".to_owned(),
                prefix: "/cell-blobs/".to_owned(),
                endpoint: Some("http://127.0.0.1:4566".to_owned()),
            })
        );

        let default_prefix = Environment::load(
            &MockEnv::new()
                .set(key::ARTIFACT_BUCKET, "nessa-cell-01")
                .set(key::ARTIFACT_REGION, "us-west-2")
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566"),
        )
        .unwrap();
        assert_eq!(
            default_prefix.artifact_blobs(),
            Some(&BlobSettings {
                region: "us-west-2".to_owned(),
                bucket: "nessa-cell-01".to_owned(),
                prefix: String::new(),
                endpoint: Some("http://127.0.0.1:4566".to_owned()),
            })
        );

        assert!(Environment::load(&MockEnv::new().set(key::ARTIFACT_BUCKET, "b")).is_err());
        assert!(Environment::load(&MockEnv::new().set(key::ARTIFACT_REGION, "us-east-1")).is_err());
        assert!(Environment::load(
            &MockEnv::new()
                .set(key::ARTIFACT_BUCKET, "b")
                .set(key::ARTIFACT_REGION, "us-east-1")
                .set(key::ARTIFACT_ENDPOINT, "http://127.0.0.1:4566")
                .set(key::AWS_ENDPOINT_URL, "http://127.0.0.1:4566")
        )
        .is_err());
    }

    #[test]
    fn disable_shared_docs_mirroring_parses_yes_or_unset() {
        assert!(!Environment::load(&MockEnv::new())
            .unwrap()
            .disable_shared_docs_mirroring());
        assert!(
            Environment::load(&MockEnv::new().set(key::DISABLE_SHARED_DOCS_MIRRORING, "yes"))
                .unwrap()
                .disable_shared_docs_mirroring()
        );
        assert!(
            Environment::load(&MockEnv::new().set(key::DISABLE_SHARED_DOCS_MIRRORING, "no"))
                .is_err()
        );
    }

    #[test]
    fn cloudflare_r2_artifact_blobs_config_is_accepted() {
        let r2 = Environment::load(
            &MockEnv::new()
                .set(key::ARTIFACT_BUCKET, "nessa-cell-shared-1")
                .set(key::ARTIFACT_REGION, "auto")
                .set(
                    key::ARTIFACT_ENDPOINT,
                    "https://acct123.r2.cloudflarestorage.com",
                )
                .set(key::ARTIFACT_PREFIX, "blobs"),
        )
        .unwrap();
        assert_eq!(
            r2.artifact_blobs(),
            Some(&BlobSettings {
                region: "auto".to_owned(),
                bucket: "nessa-cell-shared-1".to_owned(),
                prefix: "blobs".to_owned(),
                endpoint: Some("https://acct123.r2.cloudflarestorage.com".to_owned()),
            })
        );
    }
}
