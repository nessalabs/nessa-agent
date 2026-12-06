use super::{
    reaches_route53, CloudFormationStacks, GatewayRelease, KeyExport, NoZones, ProfileKeys,
    Route53Zones, SsmHostImages, Template, ROUTE53_ENDPOINT, ROUTE53_REGION,
};
use crate::application::{Accounts, GatewayOrigin, Opened, Served, StackError, Zones};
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

struct StandInOrigin {
    endpoint: String,
    stacks: Arc<CloudFormationStacks>,
}

#[async_trait]
impl GatewayOrigin for StandInOrigin {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        Ok(Some(Served {
            origin: self.endpoint.clone(),
            point_at: self
                .stacks
                .served()
                .await?
                .and_then(|served| served.point_at),
        }))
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
        let (stacks_at, images_at, zones_at, zones_region) = match &self.reach {
            Reach::Aws => (
                CloudFormationStacks::endpoint(region),
                SsmHostImages::endpoint(region),
                ROUTE53_ENDPOINT.to_owned(),
                ROUTE53_REGION,
            ),
            Reach::StandIn(endpoint) => {
                (endpoint.clone(), endpoint.clone(), endpoint.clone(), region)
            }
        };
        let zones: Arc<dyn Zones> = if reaches_route53(region) {
            Arc::new(Route53Zones::new(
                &zones_at,
                zones_region,
                Arc::clone(&keys),
                self.timing.call,
            )?)
        } else {
            Arc::new(NoZones)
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
            zones,
            self.timing.poll,
        ));
        let origin: Arc<dyn GatewayOrigin> = match &self.reach {
            Reach::Aws => stacks.clone(),
            Reach::StandIn(endpoint) => Arc::new(StandInOrigin {
                endpoint: endpoint.clone(),
                stacks: Arc::clone(&stacks),
            }),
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
