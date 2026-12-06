use super::{
    CloudFormationStacks, GatewayOrigin, GatewayRelease, KeyExport, ProfileKeys, SsmHostImages,
    Template,
};
use crate::application::{Accounts, Opened, StackError};
use crate::domain::{profiles, Profile};
use async_trait::async_trait;
use nessa_aws::AwsCredentials;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reach {
    Aws,
    StandIn(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timing {
    pub call: Duration,
    pub poll: Duration,
    pub release_poll: Duration,
    pub release_asks: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            call: Duration::from_secs(30),
            poll: Duration::from_secs(5),
            release_poll: Duration::from_secs(10),
            release_asks: 90,
        }
    }
}

pub struct ProfileAccounts {
    pub config_file: PathBuf,
    pub credentials_file: PathBuf,
    pub export: Arc<dyn KeyExport>,
    pub template: Template,
    pub reach: Reach,
    pub timing: Timing,
}

struct FixedOrigin(String);

#[async_trait]
impl GatewayOrigin for FixedOrigin {
    async fn origin(&self) -> Result<Option<String>, StackError> {
        Ok(Some(self.0.clone()))
    }
}

async fn text(path: &PathBuf) -> String {
    tokio::fs::read_to_string(path).await.unwrap_or_default()
}

#[async_trait]
impl Accounts for ProfileAccounts {
    async fn profiles(&self) -> Vec<Profile> {
        profiles(
            &text(&self.config_file).await,
            &text(&self.credentials_file).await,
        )
    }

    async fn open(&self, profile: &Profile, region: &str) -> Result<Opened, StackError> {
        let keys: Arc<dyn AwsCredentials> = Arc::new(
            ProfileKeys::new(
                &profile.name,
                Arc::clone(&self.export),
                self.credentials_file.clone(),
            )
            .map_err(|error| StackError::Denied(error.to_string()))?,
        );
        let (stacks_at, images_at) = match &self.reach {
            Reach::Aws => (
                CloudFormationStacks::endpoint(region),
                SsmHostImages::endpoint(region),
            ),
            Reach::StandIn(endpoint) => (endpoint.clone(), endpoint.clone()),
        };
        let images = Arc::new(SsmHostImages::new(
            &images_at,
            region,
            Arc::clone(&keys),
            self.timing.call,
        )?);
        let stacks = Arc::new(CloudFormationStacks::new(
            CloudFormationStacks::api(&stacks_at, region, keys, self.timing.call)?,
            self.template.clone(),
            images,
            self.timing.poll,
        ));
        let origin: Arc<dyn GatewayOrigin> = match &self.reach {
            Reach::Aws => stacks.clone(),
            Reach::StandIn(endpoint) => Arc::new(FixedOrigin(endpoint.clone())),
        };
        let releases = Arc::new(GatewayRelease::new(
            Arc::clone(&origin),
            self.timing.call,
            self.timing.release_poll,
            self.timing.release_asks,
        )?);
        Ok(Opened {
            stacks,
            releases,
            origin,
        })
    }
}
