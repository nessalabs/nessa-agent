use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway_work::github::{
    DurableGithubAudit, GithubTokenVault, GithubVaultAccess, RunTasks,
};
use nessa_github::application::{
    ApiFailure, DeviceAuthorization, DeviceCode, GithubApi, GithubResponse, PollAnswer,
};
use nessa_github::domain::{
    AccessToken, ConnectEnd, GithubAccount, GithubReadKind, GithubRepository, GithubStatus,
};
use nessa_github_access::{GithubConnections, Tasks};
use nessa_local_storage::create_directory;
use nessa_timer::{manual::ManualTimer, OsEntropy};
use nessa_vault::application::{Clock, ObservationClock, Vault, VaultSecret};
use nessa_vault::domain::{EntryName, Failure};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit};

struct Time;

impl Clock for Time {
    fn seconds(&self) -> u64 {
        0
    }
}

impl ObservationClock for Time {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1793030400000)
    }
}

impl nessa_auth_ports::application::ports::Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        1793030400000
    }
}

struct Unasked;

#[async_trait]
impl GithubApi for Unasked {
    async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure> {
        panic!("GitHub was asked for a code")
    }

    async fn poll(&self, _: &DeviceCode) -> Result<PollAnswer, ApiFailure> {
        panic!("GitHub was polled")
    }

    async fn account(&self, _: &AccessToken) -> Result<GithubAccount, ApiFailure> {
        panic!("GitHub was asked whose token it is")
    }

    async fn read_repository(
        &self,
        _: &AccessToken,
        _: &GithubRepository,
        _: GithubReadKind,
        _: Option<&str>,
    ) -> GithubResponse {
        panic!("GitHub was read")
    }
}

fn audit(root: &Path) -> Arc<DurableGithubAudit> {
    Arc::new(DurableGithubAudit::new(
        root.join("github-audit"),
        Arc::new(Time),
    ))
}

fn timer() -> Arc<ManualTimer> {
    Arc::new(ManualTimer::default())
}

#[tokio::test]
async fn a_locked_startup_removes_a_plaintext_sign_in() {
    let root = tempfile::tempdir().unwrap();
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            root.path().join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(root.path().join("audit"), Arc::new(Time))),
        Arc::new(Time),
    );
    let directory = root.path().join("github");
    create_directory(&directory).unwrap();
    let file = directory.join("sign-in.json");
    std::fs::write(
        &file,
        br#"{"accountId":7,"login":"octo","token":"ghu_locked_startup"}"#,
    )
    .unwrap();
    let access = Arc::new(GithubVaultAccess(vault.clone()));
    assert!(vault.unlocked_generation().is_none());
    let store = Arc::new(GithubTokenVault::new(
        directory,
        Arc::new(VaultSecret::new(
            vault,
            EntryName::new("github-sign-in").unwrap(),
        )),
    ));
    let start = |store| {
        let (access, audit) = (access.clone(), audit(root.path()));
        async move {
            GithubConnections::load(
                Arc::new(Unasked),
                access,
                store,
                audit,
                timer(),
                Arc::new(RunTasks),
            )
            .await
        }
    };
    let connections = start(store.clone()).await;
    assert!(!file.exists());
    assert_eq!(
        connections.status(),
        GithubStatus::SignedOut {
            last: None,
            unrecorded: false,
        }
    );
    let connections = start(store).await;
    assert!(!file.exists());
    assert_eq!(
        connections.status(),
        GithubStatus::SignedOut {
            last: None,
            unrecorded: false,
        }
    );
}

#[tokio::test]
async fn a_plaintext_sign_in_that_cannot_be_removed_fails_startup() {
    let root = tempfile::tempdir().unwrap();
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            root.path().join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(root.path().join("audit"), Arc::new(Time))),
        Arc::new(Time),
    );
    let directory = root.path().join("github");
    create_directory(&directory.join("sign-in.json")).unwrap();
    let access = Arc::new(GithubVaultAccess(vault.clone()));
    let store = Arc::new(GithubTokenVault::new(
        directory.clone(),
        Arc::new(VaultSecret::new(
            vault,
            EntryName::new("github-sign-in").unwrap(),
        )),
    ));
    let connections = GithubConnections::load(
        Arc::new(Unasked),
        access,
        store,
        audit(root.path()),
        timer(),
        Arc::new(RunTasks),
    )
    .await;
    assert!(directory.join("sign-in.json").is_dir());
    assert_eq!(
        connections.status(),
        GithubStatus::SignedOut {
            last: Some(ConnectEnd::StoreUnavailable),
            unrecorded: false,
        }
    );
}

#[tokio::test]
async fn spec_workarea_012_sign_in_work_keeps_the_run_that_asked() {
    let asked = nessa_telemetry::Run::here();
    let (told, seen) = tokio::sync::oneshot::channel();
    let id = asked.id();
    asked
        .carry(async move {
            RunTasks.spawn(Box::pin(async move {
                let _ = told.send(nessa_telemetry::Run::here().id());
            }));
        })
        .await;
    assert_eq!(seen.await.unwrap(), id);
}

#[test]
fn spec_chatview_030_every_repository_a_card_can_name_is_one_we_read() {
    let parts = ["a", "A-9", "-a", "a_b", "a.b", ".", "..", "", "a/b", "é"];
    let long = "a".repeat(101);
    for owner in parts.into_iter().chain([&long[..39], &long[..40]]) {
        for name in parts.into_iter().chain([&long[..100], &long[..]]) {
            assert!(
                !nessa_types::github_repository::is_github_repository(owner, name)
                    || GithubRepository::new(owner, name).is_ok(),
                "{owner}/{name}"
            );
        }
    }
}
