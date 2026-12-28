use async_trait::async_trait;
use nessa_aws_setup::application::{
    Desk, Release, ReleaseSource, SandboxArchive, SignIn, StackError, SIGN_IN_DEADLINE,
};
use nessa_aws_setup::infrastructure::{
    lifetime, AwsCli, AwsDoors, AwsFiles, FileSetupAudit, ProfileAccounts, Reach, Template, Timing,
};
use nessa_gateway_machines::workspaces::infrastructure::BoxReleases;
use nessa_gateway_machines::AwsBrowserReturns;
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
        let sandbox = self
            .0
            .sandbox_archive(&release.version)
            .await
            .map_err(|error| StackError::Unavailable(error.to_string()))?
            .map(|archive| SandboxArchive {
                url: archive.url,
                sha256: archive.sha256,
            });
        Ok(Release {
            version: release.version,
            bundle_url: release.bundle_url,
            bundle_sha256: release.bundle_sha256,
            sandbox,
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
                sandbox: Some(SandboxArchive {
                    url: text("sandboxArchiveUrl")?,
                    sha256: text("sandboxArchiveSha256")?,
                }),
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

pub(super) struct CloudAws {
    pub desk: Arc<Desk>,
    pub sign_in: Arc<SignIn>,
}

fn files() -> Option<AwsFiles> {
    Some(AwsFiles::new(
        aws_file("AWS_CONFIG_FILE", "config")?,
        aws_file("AWS_SHARED_CREDENTIALS_FILE", "credentials")?,
        crate::env::home_folder_from_system()?.join(".aws/sso/cache"),
        aws_file("AWS_LOGIN_CACHE_DIRECTORY", "login/cache")?,
    ))
}

pub(super) fn compose(releases: Arc<dyn BoxReleases>, audit_folder: PathBuf) -> Option<CloudAws> {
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
    let files = Arc::new(files()?);
    let doors = AwsDoors::new(reach.clone(), timing.call)
        .inspect_err(|problem| tracing::error!(problem, "AWS sign-in can't start"))
        .ok()?;
    let audit = Arc::new(FileSetupAudit::new(audit_folder));
    let sign_in = SignIn::new(
        Arc::new(doors.clone()),
        Arc::new(AwsBrowserReturns),
        files.clone(),
        audit.clone(),
        SIGN_IN_DEADLINE,
        lifetime().ok()?,
    );
    let file = Arc::new(template.clone());
    let accounts = ProfileAccounts {
        files,
        doors,
        export: Arc::new(AwsCli::new("aws")),
        template,
        reach,
        timing,
    };
    let desk = Desk::new(
        Arc::new(accounts),
        source,
        file,
        audit,
        poll,
        lifetime().ok()?,
    );
    Some(CloudAws {
        desk: Arc::new(desk),
        sign_in: Arc::new(sign_in),
    })
}
