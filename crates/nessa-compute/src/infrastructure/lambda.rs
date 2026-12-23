use std::{collections::BTreeMap, net::IpAddr, path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_lambda_client::{
    ImageChoice, Instance, InstanceStatus, LambdaClient, LambdaError, Launch, Pace, Reason, Tag,
};
use zeroize::Zeroizing;

use crate::{
    application::ComputeProvider,
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, GroupName, Machine, MachineId,
        MachineSpec, MachineState, MachineTags, Offer, Refusal, Regions,
    },
    infrastructure::Programs,
};
use ssh::Ssh;

mod ssh;

const LONGEST_TIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const GROUP: &str = "nessa-group";
const INDEX: &str = "nessa-index";
const UNTIL: &str = "nessa-until";
const ASK: &str = "nessa-ask";

#[derive(Clone)]
pub struct LambdaAccount {
    pub api_key: Zeroizing<String>,
    pub ssh_key_name: String,
    pub ssh_private_key: Zeroizing<String>,
}

#[async_trait]
pub trait LambdaKeys: Send + Sync + 'static {
    async fn account(&self) -> Result<LambdaAccount, ComputeError>;
}

pub struct LambdaConfig {
    pub api: String,
    pub ssh: PathBuf,
    pub env: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    pub folder: PathBuf,
    pub pace: Pace,
}

pub struct LambdaProvider {
    api: LambdaClient,
    ssh: Ssh,
    keys: Arc<dyn LambdaKeys>,
}

impl LambdaProvider {
    pub fn new(
        config: LambdaConfig,
        keys: Arc<dyn LambdaKeys>,
        programs: Arc<dyn Programs>,
    ) -> Result<Self, ComputeError> {
        Ok(Self {
            api: LambdaClient::new(&config.api, config.pace)
                .map_err(|error| Refusal::Rejected(error.to_string()))?,
            ssh: Ssh {
                program: config.ssh,
                env: config.env,
                folder: config.folder,
                programs,
            },
            keys,
        })
    }

    pub async fn connect(
        &self,
        api_key: Zeroizing<String>,
        key_name: &str,
    ) -> Result<LambdaAccount, ComputeError> {
        let made = self.api.make_ssh_key(&api_key, key_name).await;
        Ok(LambdaAccount {
            api_key,
            ssh_key_name: key_name.to_owned(),
            ssh_private_key: made.map_err(failed)?.private_key,
        })
    }

    async fn instance(&self, id: &MachineId) -> Result<Instance, ComputeError> {
        let account = self.keys.account().await?;
        self.api
            .instances(&account.api_key)
            .await
            .map_err(failed)?
            .into_iter()
            .find(|instance| instance.id == id.as_str())
            .ok_or(ComputeError::NotFound)
    }
}

fn failed(error: LambdaError) -> ComputeError {
    let refused = match error {
        LambdaError::NotDone(why) => return ComputeError::Unavailable(why),
        LambdaError::MaybeDone(why) => return ComputeError::Uncertain(why),
        LambdaError::Refused(refused) => refused,
    };
    match refused.reason() {
        Reason::KeyRefused => Refusal::KeyRefused.into(),
        Reason::NoRoom => Refusal::NoRoom.into(),
        Reason::Quota => Refusal::Quota.into(),
        Reason::AccountInactive | Reason::BillingAddress => {
            Refusal::Account(refused.message).into()
        }
        Reason::NotFound
        | Reason::Duplicate
        | Reason::FilesystemInUse
        | Reason::FilesystemElsewhere
        | Reason::Invalid
        | Reason::Other => Refusal::Rejected(refused.to_string()).into(),
    }
}

fn machine(instance: &Instance) -> Result<Option<Machine>, ComputeError> {
    if instance.status.is_over() {
        return Ok(None);
    }
    let state = match instance.status {
        InstanceStatus::Booting => MachineState::Starting,
        InstanceStatus::Active => MachineState::Ready,
        InstanceStatus::Terminating => MachineState::Stopping,
        _ => MachineState::Broken,
    };
    let tags: BTreeMap<&str, &str> = instance
        .tags
        .iter()
        .map(|tag| (tag.key.as_str(), tag.value.as_str()))
        .collect();
    let Some(group) = tags.get(GROUP) else {
        return Ok(None);
    };
    let id = MachineId::parse(&instance.id).map_err(|_| {
        ComputeError::Unavailable("Lambda named a machine in a way Nessa cannot read".to_owned())
    })?;
    let tags = MachineTags {
        group,
        index: tags.get(INDEX).copied(),
        ask: tags.get(ASK).copied(),
        until: tags.get(UNTIL).copied(),
    };
    Ok(Some(tags.machine(
        id,
        &instance.instance_type.name,
        Some(&instance.region.name),
        state,
    )))
}

#[async_trait]
impl ComputeProvider for LambdaProvider {
    fn cloud(&self) -> ComputeCloud {
        ComputeCloud::Lambda
    }

    fn longest_time(&self) -> Duration {
        LONGEST_TIME
    }

    async fn offers(&self) -> Result<Vec<Offer>, ComputeError> {
        let account = self.keys.account().await?;
        let types = self
            .api
            .instance_types(&account.api_key)
            .await
            .map_err(failed)?;
        Ok(types
            .into_values()
            .map(|offered| Offer {
                gpu: (offered.instance_type.specs.gpus > 0)
                    .then_some(offered.instance_type.gpu_description),
                shape: offered.instance_type.name,
                gpus: offered.instance_type.specs.gpus,
                cents_per_hour: offered.instance_type.price_cents_per_hour,
                regions: Regions::WithRoom(
                    offered
                        .regions_with_capacity_available
                        .into_iter()
                        .map(|region| region.name)
                        .collect(),
                ),
            })
            .collect())
    }

    async fn list(&self, group: Option<&GroupName>) -> Result<Vec<Machine>, ComputeError> {
        let account = self.keys.account().await?;
        let instances = self.api.instances(&account.api_key).await.map_err(failed)?;
        let mut machines = Vec::with_capacity(instances.len());
        for instance in &instances {
            machines.extend(machine(instance)?);
        }
        machines.retain(|machine| group.is_none_or(|group| machine.group == *group));
        Ok(machines)
    }

    async fn start(&self, spec: &MachineSpec) -> Result<Machine, ComputeError> {
        let Some(region) = &spec.region else {
            return Err(Refusal::NoRoom.into());
        };
        let account = self.keys.account().await?;
        let tag = |key: &str, value: String| Tag {
            key: key.to_owned(),
            value,
        };
        let mut launch = Launch::new(region, &spec.shape, &account.ssh_key_name);
        launch.name = Some(spec.group.machine(spec.index));
        launch.image = spec.image.clone().map(ImageChoice::Family);
        launch.tags = vec![
            tag(GROUP, spec.group.as_str().to_owned()),
            tag(INDEX, spec.index.to_string()),
            tag(UNTIL, spec.until.to_string()),
            tag(ASK, spec.ask.as_str().to_owned()),
        ];
        let id = self
            .api
            .launch(&account.api_key, &launch)
            .await
            .map_err(failed)?;
        let id = MachineId::parse(&id)
            .map_err(|_| ComputeError::Uncertain("Lambda named no machine".to_owned()))?;
        Ok(Machine {
            id,
            group: spec.group.clone(),
            index: spec.index,
            shape: spec.shape.clone(),
            region: spec.region.clone(),
            ask: spec.ask.clone(),
            state: MachineState::Starting,
            until: spec.until,
        })
    }

    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError> {
        let account = self.keys.account().await?;
        let ids: Vec<&str> = machines.iter().map(MachineId::as_str).collect();
        match self.api.terminate(&account.api_key, &ids).await {
            Err(LambdaError::Refused(refused)) if refused.reason() == Reason::NotFound => {
                let listed = self.api.instances(&account.api_key).await.map_err(failed)?;
                let left: Vec<&str> = ids
                    .into_iter()
                    .filter(|id| {
                        listed
                            .iter()
                            .any(|instance| instance.id == **id && !instance.status.is_over())
                    })
                    .collect();
                if !left.is_empty() {
                    self.api.terminate(&account.api_key, &left).await.map_err(
                        |error| match error {
                            LambdaError::Refused(refused)
                                if refused.reason() == Reason::NotFound =>
                            {
                                ComputeError::NotFound
                            }
                            other => failed(other),
                        },
                    )?;
                }
            }
            answered => answered.map_err(failed)?,
        }
        self.ssh.forget(machines);
        Ok(())
    }

    async fn run(&self, machine: &Machine, command: &Command) -> Result<CommandEnd, ComputeError> {
        let instance = self.instance(&machine.id).await?;
        let address = instance
            .ip
            .as_deref()
            .and_then(|ip| ip.parse::<IpAddr>().ok())
            .filter(|_| instance.status == InstanceStatus::Active)
            .ok_or_else(|| ComputeError::Unavailable("the machine is not ready".to_owned()))?;
        let account = self.keys.account().await?;
        self.ssh
            .run(&machine.id, address, &account.ssh_private_key, command)
            .await
    }

    async fn private_address(&self, machine: &Machine) -> Result<Option<IpAddr>, ComputeError> {
        let instance = self.instance(&machine.id).await?;
        Ok(instance.private_ip.and_then(|ip| ip.parse().ok()))
    }
}
