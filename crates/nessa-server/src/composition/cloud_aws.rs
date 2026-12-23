use async_trait::async_trait;
use nessa_aws_setup::application::{Desk, Release, ReleaseSource, StackError};
use nessa_aws_setup::infrastructure::{
    lifetime, AwsCli, FileSetupAudit, ProfileAccounts, Reach, Template, Timing,
};
use nessa_gateway_machines::workspaces::infrastructure::BoxReleases;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

struct PublishedRelease(Arc<dyn BoxReleases>);

#[async_trait]
impl ReleaseSource for PublishedRelease {
    async fn current(&self) -> Result<Release, StackError> {
        let release = self
            .0
            .release()
            .await
            .map_err(|error| StackError::Unavailable(error.to_string()))?;
        Ok(Release {
            version: release.version,
            bundle_url: release.bundle_url,
            bundle_sha256: release.bundle_sha256,
        })
    }
}

struct FixedRelease(Release);

#[async_trait]
impl ReleaseSource for FixedRelease {
    async fn current(&self) -> Result<Release, StackError> {
        Ok(self.0.clone())
    }
}

struct StandIn {
    endpoint: String,
    release: Release,
}

fn stand_in() -> Option<StandIn> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let path = std::env::var_os("NESSA_AWS_STAND_IN")?;
    let described = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    let text = |name: &str| Some(described.as_ref()?.get(name)?.as_str()?.to_owned());
    let read = (|| {
        Some(StandIn {
            endpoint: text("endpoint")?,
            release: Release {
                version: text("version")?,
                bundle_url: text("bundleUrl")?,
                bundle_sha256: text("bundleSha256")?,
            },
        })
    })();
    if read.is_none() {
        tracing::error!("NESSA_AWS_STAND_IN does not describe a stand-in; using AWS");
    }
    read
}

fn aws_file(named_by: &str, name: &str) -> Option<PathBuf> {
    std::env::var_os(named_by).map(PathBuf::from).or_else(|| {
        Some(
            crate::env::home_folder_from_system()?
                .join(".aws")
                .join(name),
        )
    })
}

pub(super) fn compose(releases: Arc<dyn BoxReleases>, audit_folder: PathBuf) -> Option<Arc<Desk>> {
    let template = match Template::shipped() {
        Ok(template) => template,
        Err(problem) => {
            tracing::error!(problem, "the AWS template this build ships does not read");
            return None;
        }
    };
    let (reach, timing, source): (_, _, Arc<dyn ReleaseSource>) = match stand_in() {
        Some(stand_in) => (
            Reach::StandIn(stand_in.endpoint),
            Timing {
                call: Duration::from_secs(10),
                poll: Duration::from_millis(50),
                release_poll: Duration::from_millis(50),
                release_asks: 40,
            },
            Arc::new(FixedRelease(stand_in.release)),
        ),
        None => (
            Reach::Aws,
            Timing::default(),
            Arc::new(PublishedRelease(releases)),
        ),
    };
    let poll = timing.poll;
    let accounts = ProfileAccounts {
        config_file: aws_file("AWS_CONFIG_FILE", "config")?,
        credentials_file: aws_file("AWS_SHARED_CREDENTIALS_FILE", "credentials")?,
        export: Arc::new(AwsCli::new("aws")),
        template,
        reach,
        timing,
    };
    Some(Arc::new(Desk::new(
        Arc::new(accounts),
        source,
        Arc::new(FileSetupAudit::new(audit_folder)),
        poll,
        lifetime().ok()?,
    )))
}
