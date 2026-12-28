use crate::workspaces::domain::{
    BoatConnection, Cloud, CloudConnection, Failure, MadeFrom, PublicOrigin,
};
use async_trait::async_trait;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use workspace_sdk::{domain::machines::MachineError, ports::IMachines};

#[async_trait]
pub trait Settings: Send + Sync {
    async fn read(&self) -> Result<CloudConnection, Failure>;
    fn generation(&self) -> Result<u64, Failure>;
    async fn save(&self, generation: u64, connection: CloudConnection) -> Result<(), Failure>;
    async fn clear(&self) -> Result<(), Failure>;
}
#[async_trait]
pub trait BoxCloud: Send + Sync {
    async fn validate(&self, connection: &CloudConnection) -> Result<(), Failure>;
    fn machines(
        &self,
        connection: &CloudConnection,
        made_from: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError>;
    fn new_box(&self, connection: &CloudConnection) -> MadeFrom;
    async fn publish(
        &self,
        connection: &CloudConnection,
        id: &str,
        port: u16,
    ) -> Result<Option<PublicOrigin>, MachineError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceCause {
    Chosen,
    Disconnected,
}
impl ChoiceCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chosen => "chosen",
            Self::Disconnected => "disconnected",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryEvent {
    CloudChosen {
        before: Cloud,
        after: Cloud,
        cause: ChoiceCause,
        by: String,
    },
}
pub trait RecoveryAudit: Send + Sync {
    fn record(&self, event: &RecoveryEvent) -> Result<(), Failure>;
}

#[async_trait]
pub trait CloudChoice: Send + Sync {
    async fn read(&self) -> Result<Option<Cloud>, Failure>;
    async fn save(&self, cloud: Option<Cloud>) -> Result<(), Failure>;
}
struct OnlyCloud(Cloud);
#[async_trait]
impl CloudChoice for OnlyCloud {
    async fn read(&self) -> Result<Option<Cloud>, Failure> {
        Ok(Some(self.0))
    }
    async fn save(&self, cloud: Option<Cloud>) -> Result<(), Failure> {
        if cloud.is_none_or(|cloud| cloud == self.0) {
            Ok(())
        } else {
            Err(Failure::InvalidInput)
        }
    }
}

#[async_trait]
pub trait Agent37Enrollment: Send + Sync {
    async fn connection(
        &self,
        key: zeroize::Zeroizing<String>,
    ) -> Result<crate::workspaces::domain::Agent37Connection, Failure>;
}

#[derive(Clone)]
struct CloudParts {
    cloud: Cloud,
    settings: Arc<dyn Settings>,
    provider: Arc<dyn BoxCloud>,
}

async fn read_connection(parts: &CloudParts) -> Result<CloudConnection, Failure> {
    let connection = parts.settings.read().await?;
    if connection.cloud() != parts.cloud {
        return Err(Failure::Storage);
    }
    Ok(connection)
}

#[derive(Clone)]
pub struct Workspaces {
    clouds: Arc<Vec<CloudParts>>,
    choice: Arc<dyn CloudChoice>,
    choosing: Arc<tokio::sync::Mutex<()>>,
    agent37: Option<Arc<dyn Agent37Enrollment>>,
    recovery: Arc<dyn RecoveryAudit>,
    image: Option<String>,
    boat_sign_in: Option<Arc<super::BoatSignIn>>,
}
impl Workspaces {
    pub fn new(
        settings: Arc<dyn Settings>,
        provider: Arc<dyn BoxCloud>,
        recovery: Arc<dyn RecoveryAudit>,
    ) -> Self {
        Self {
            image: None,
            clouds: Arc::new(vec![CloudParts {
                cloud: Cloud::Boat,
                settings,
                provider,
            }]),
            choice: Arc::new(OnlyCloud(Cloud::Boat)),
            choosing: Arc::default(),
            agent37: None,
            recovery,
            boat_sign_in: None,
        }
    }
    pub fn with_cloud(
        mut self,
        cloud: Cloud,
        settings: Arc<dyn Settings>,
        provider: Arc<dyn BoxCloud>,
        choice: Arc<dyn CloudChoice>,
    ) -> Self {
        let mut clouds = (*self.clouds).clone();
        clouds.retain(|parts| parts.cloud != cloud);
        clouds.push(CloudParts {
            cloud,
            settings,
            provider,
        });
        self.clouds = Arc::new(clouds);
        self.choice = choice;
        self
    }
    fn parts(&self, cloud: Cloud) -> Result<&CloudParts, Failure> {
        self.clouds
            .iter()
            .find(|parts| parts.cloud == cloud)
            .ok_or(Failure::NotConfigured)
    }
    pub fn settings(&self, cloud: Cloud) -> Option<Arc<dyn Settings>> {
        self.parts(cloud).ok().map(|parts| parts.settings.clone())
    }
    pub async fn cloud(&self) -> Result<Cloud, Failure> {
        let chosen = self.choice.read().await?;
        self.destination(chosen, None).await
    }
    async fn destination(
        &self,
        chosen: Option<Cloud>,
        leaving: Option<Cloud>,
    ) -> Result<Cloud, Failure> {
        if let Some(chosen) = chosen {
            return Ok(chosen);
        }
        let mut connected = Vec::new();
        for parts in self.clouds.iter() {
            if Some(parts.cloud) != leaving
                && read_connection(parts).await.err() != Some(Failure::NotConfigured)
            {
                connected.push(parts.cloud);
            }
        }
        match connected.as_slice() {
            [only] => Ok(*only),
            _ => Ok(Cloud::Boat),
        }
    }
    pub async fn choose(&self, cloud: Cloud, by: &str) -> Result<(), Failure> {
        let _choosing = self.choosing.lock().await;
        read_connection(self.parts(cloud)?).await?;
        let chosen = self.choice.read().await?;
        if chosen == Some(cloud) {
            return Ok(());
        }
        let before = self.destination(chosen, None).await?;
        self.record_recovery(&RecoveryEvent::CloudChosen {
            before,
            after: cloud,
            cause: ChoiceCause::Chosen,
            by: by.to_owned(),
        })?;
        self.choice.save(Some(cloud)).await
    }
    pub async fn connected(&self) -> bool {
        match self
            .cloud()
            .await
            .and_then(|cloud| self.parts(cloud).cloned())
        {
            Ok(parts) => parts.settings.read().await.is_ok(),
            Err(_) => false,
        }
    }
    fn record_recovery(&self, event: &RecoveryEvent) -> Result<(), Failure> {
        catch_unwind(AssertUnwindSafe(|| self.recovery.record(event)))
            .unwrap_or(Err(Failure::Storage))
    }
    pub(crate) fn image(&self) -> Option<String> {
        self.image.clone()
    }
    pub fn with_image(mut self, image: Option<&str>) -> Self {
        self.image = image.map(str::to_owned);
        self
    }
    pub async fn save_agent37_key(&self, key: zeroize::Zeroizing<String>) -> Result<(), Failure> {
        let enrollment = self.agent37.clone().ok_or(Failure::NotConfigured)?;
        let connection = enrollment.connection(key).await?;
        self.save(CloudConnection::Agent37(connection)).await
    }
    pub fn with_boat_sign_in(mut self, sign_in: Arc<super::BoatSignIn>) -> Self {
        self.boat_sign_in = Some(sign_in);
        self
    }
    pub fn boat_sign_in(&self) -> Option<&Arc<super::BoatSignIn>> {
        self.boat_sign_in.as_ref()
    }
    pub fn with_agent37_enrollment(mut self, enrollment: Arc<dyn Agent37Enrollment>) -> Self {
        self.agent37 = Some(enrollment);
        self
    }
    pub async fn save_token(&self, token: String) -> Result<(), Failure> {
        let image = self.image().ok_or(Failure::WorkerUnavailable)?;
        self.save(CloudConnection::Boat(BoatConnection::new(
            token,
            "nessa".into(),
            image,
        )?))
        .await
    }
    pub async fn disconnect(&self, cloud: Cloud, by: &str) -> Result<(), Failure> {
        let _choosing = self.choosing.lock().await;
        let parts = self.parts(cloud)?.clone();
        let chosen = self.choice.read().await;
        let before = match &chosen {
            Ok(chosen) => self.destination(*chosen, None).await,
            Err(failure) => Err(*failure),
        };
        parts.settings.clear().await?;
        let (chosen, before) = (chosen?, before?);
        let kept = chosen.filter(|chosen| *chosen != cloud);
        let after = self.destination(kept, Some(cloud)).await?;
        if kept != chosen {
            self.choice.save(kept).await?;
        }
        if before != after {
            self.record_recovery(&RecoveryEvent::CloudChosen {
                before,
                after,
                cause: ChoiceCause::Disconnected,
                by: by.to_owned(),
            })?;
        }
        Ok(())
    }
    pub async fn save(&self, connection: CloudConnection) -> Result<(), Failure> {
        let parts = self.parts(connection.cloud())?;
        let generation = parts.settings.generation()?;
        parts.provider.validate(&connection).await?;
        parts.settings.save(generation, connection).await
    }
}
