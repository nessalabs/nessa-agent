use std::sync::{Arc, Mutex};

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_app_package::{InlineAsset, InlinePackage, LentTool};
use nessa_types::app_identity::ExtensionAppId;
use sha2::{Digest, Sha256};

use nessa_auth_ports::application::app_credential::{
    AppCredentialSnapshot, AppCredentials, AppRights,
};
use nessa_auth_ports::application::ports::{AccessError, CredentialEvidence, PortFuture};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::domain::{AudienceId, CredentialId};
use nessa_gateway_work::installed_apps::{
    catalogue_fits, listing_fits, CedarAppVersionPolicy, SqliteAppStore,
};
use nessa_installed_apps::application::{
    AppActivity, AppActor, AppConversations, AppCredentialAuthority, AppProjects, ApprovalChange,
    AppsAudit, AppsCaller, AppsCause, AppsError, AppsEvent, AppsRecord, AuditUnavailable,
    ConversationsUnavailable, CredentialRefusal, InstalledApps, IssuedAppCredential, SetupChoice,
};

#[derive(Default)]
struct Kept {
    records: Mutex<Vec<AppsRecord>>,
    refuse_from: Mutex<Option<usize>>,
    refuse_once_at: Mutex<Option<usize>>,
}

impl AppsAudit for Kept {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        let mut records = self.records.lock().unwrap();
        let mut once = self.refuse_once_at.lock().unwrap();
        if *once == Some(records.len()) {
            *once = None;
            return Err(AuditUnavailable);
        }
        if self
            .refuse_from
            .lock()
            .unwrap()
            .is_some_and(|from| records.len() >= from)
        {
            return Err(AuditUnavailable);
        }
        records.push(record.clone());
        Ok(())
    }
}

fn owner() -> AppsCaller {
    AppsCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "desktop".into(),
        audience_id: "gateway".into(),
    }
}

fn apps() -> (tempfile::TempDir, InstalledApps, Arc<Kept>) {
    apps_fitting(listing_fits)
}

fn apps_fitting(
    fits: nessa_installed_apps::application::ListingFits,
) -> (tempfile::TempDir, InstalledApps, Arc<Kept>) {
    apps_with(fits, catalogue_fits)
}

fn apps_with(
    fits: nessa_installed_apps::application::ListingFits,
    catalogue: nessa_installed_apps::application::CatalogueFits,
) -> (tempfile::TempDir, InstalledApps, Arc<Kept>) {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let store = SqliteAppStore::open(&root.join("apps.sqlite3")).unwrap();
    let audit = Arc::new(Kept::default());
    let apps = InstalledApps::new(Box::new(store), audit.clone(), versions(), fits, catalogue);
    (folder, apps, audit)
}

fn versions() -> Arc<CedarAppVersionPolicy> {
    Arc::new(CedarAppVersionPolicy::new().unwrap())
}

fn events(audit: &Kept) -> Vec<AppsEvent> {
    audit
        .records
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.event.clone())
        .collect()
}

fn id(text: &str) -> ExtensionAppId {
    ExtensionAppId::new(text).unwrap()
}

fn edited(package: &InlinePackage, html: &[u8]) -> InlinePackage {
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&STANDARD.decode(&package.manifest_base64).unwrap()).unwrap();
    let declared = manifest["assets"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|asset| asset["path"] == "index.html")
        .unwrap();
    declared["sizeBytes"] = html.len().into();
    declared["sha256"] = hex::encode(Sha256::digest(html)).into();
    InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: package
            .assets
            .iter()
            .map(|asset| InlineAsset {
                path: asset.path.clone(),
                bytes_base64: if asset.path == "index.html" {
                    STANDARD.encode(html)
                } else {
                    asset.bytes_base64.clone()
                },
            })
            .collect(),
    }
}

#[tokio::test]
async fn the_reviewed_bytes_install_and_read_back_exactly() {
    let (_folder, apps, audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    assert_eq!(starter.review.app_id, "notes");
    assert_eq!(starter.review.entrypoint, "index.html");
    assert_eq!(
        apps.review(&starter.package).await.unwrap(),
        starter.review,
        "reviewing the starter finds what the starter said"
    );
    assert!(apps.installed().await.unwrap().is_empty());

    let installed = apps
        .install(
            owner(),
            "r1".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    assert_eq!(installed.app_id, "notes");
    let read = apps.read(id("notes")).await.unwrap();
    assert_eq!(
        read.package, starter.package,
        "the installed bytes are the reviewed bytes"
    );
    assert_eq!(read.review.digest, starter.review.digest);
    assert_eq!(
        events(&audit),
        vec![
            AppsEvent::InstallRequested {
                digest: starter.review.digest.clone(),
                package_version: "1.0.0".into(),
                trust: "local",
                turned_off: vec![],
                sidebar: false,
            },
            AppsEvent::Installed {
                digest: starter.review.digest.clone(),
            },
        ]
    );
    let first = audit.records.lock().unwrap()[0].clone();
    assert_eq!(first.request_id, "r1");
    assert_eq!(first.app_id, "notes");
    assert_eq!(first.caller, owner());

    assert_eq!(
        apps.install(
            owner(),
            "r1".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await
        .unwrap(),
        installed
    );
    assert_eq!(
        events(&audit)[2..],
        [AppsEvent::Installed {
            digest: starter.review.digest.clone(),
        }]
    );
    assert_eq!(apps.installed().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_package_that_is_not_the_reviewed_one_writes_nothing() {
    let (_folder, apps, audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    let swapped = edited(&starter.package, b"<!doctype html><p>not what you saw</p>");
    assert_ne!(
        apps.review(&swapped).await.unwrap().digest,
        starter.review.digest
    );
    assert_eq!(
        apps.install(
            owner(),
            "r1".into(),
            &swapped,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::ReviewStale)
    );
    let mut tampered = starter.package.clone();
    tampered.assets[0].bytes_base64 = STANDARD.encode(b"<p>tampered</p>");
    assert_eq!(
        apps.install(
            owner(),
            "r2".into(),
            &tampered,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::PackageInvalid)
    );
    assert!(apps.installed().await.unwrap().is_empty());
    assert!(events(&audit).is_empty(), "nothing was asked of the store");
}

#[tokio::test]
async fn another_package_under_an_installed_identity_is_refused() {
    let (_folder, apps, audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    apps.install(
        owner(),
        "r1".into(),
        &starter.package,
        &starter.review.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    let other = edited(&starter.package, b"<!doctype html><p>v2</p>");
    let digest = apps.review(&other).await.unwrap().digest;
    assert_eq!(
        apps.install(
            owner(),
            "r2".into(),
            &other,
            &digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AlreadyInstalled)
    );
    assert_eq!(
        apps.read(id("notes")).await.unwrap().package,
        starter.package
    );
    assert_eq!(events(&audit).len(), 2);
}

#[tokio::test]
async fn uninstall_removes_one_app_and_leaves_the_other() {
    let (_folder, apps, audit) = apps();
    for name in ["calendar", "notes"] {
        let starter = apps
            .starter(name.into(), "1.0.0".into(), None)
            .await
            .unwrap();
        apps.install(
            owner(),
            name.into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    }
    let notes = apps.read(id("notes")).await.unwrap();
    assert_eq!(
        apps.uninstall(owner(), None, "u1".into(), id("calendar"))
            .await,
        Ok("calendar".into())
    );
    let listed = apps.installed().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].app_id, "notes");
    assert_eq!(apps.read(id("notes")).await.unwrap().package, notes.package);
    assert_eq!(
        apps.read(id("calendar")).await.err(),
        Some(AppsError::NotInstalled)
    );
    assert_eq!(
        events(&audit)[4..],
        [
            AppsEvent::UninstallRequested {
                package_version: "1.0.0".into()
            },
            AppsEvent::Uninstalled,
        ]
    );
    assert_eq!(
        apps.uninstall(owner(), None, "u2".into(), id("calendar"))
            .await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(events(&audit).len(), 6);
}

#[tokio::test]
async fn a_change_that_cannot_be_recorded_is_not_made_or_not_answered_as_made() {
    let (_folder, apps, audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(
        apps.install(
            owner(),
            "r1".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    assert!(apps.installed().await.unwrap().is_empty());
    *audit.refuse_from.lock().unwrap() = Some(1);
    assert_eq!(
        apps.install(
            owner(),
            "r2".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    assert_eq!(
        apps.install(
            owner(),
            "r2".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    *audit.refuse_from.lock().unwrap() = None;
    apps.install(
        owner(),
        "r2".into(),
        &starter.package,
        &starter.review.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::Installed {
            digest: starter.review.digest.clone(),
        })
    );
}

#[tokio::test]
async fn an_uninstall_and_a_reinstall_at_once_never_remove_what_was_not_named() {
    let (_folder, apps, audit) = apps();
    let apps = Arc::new(apps);
    let one = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    let two = apps
        .starter("notes".into(), "2.0.0".into(), None)
        .await
        .unwrap();
    apps.install(
        owner(),
        "r1".into(),
        &one.package,
        &one.review.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    let first = {
        let apps = apps.clone();
        tokio::spawn(async move {
            apps.uninstall(owner(), None, "u1".into(), id("notes"))
                .await
        })
    };
    let second = {
        let apps = apps.clone();
        tokio::spawn(async move {
            let _ = apps
                .uninstall(owner(), None, "u2".into(), id("notes"))
                .await;
            apps.install(
                owner(),
                "r2".into(),
                &two.package,
                &two.review.digest,
                SetupChoice::default(),
            )
            .await
        })
    };
    let _ = first.await.unwrap();
    let _ = second.await.unwrap();
    let records = events(&audit);
    let mut there: Option<String> = Some("1.0.0".into());
    for event in &records {
        match event {
            AppsEvent::UninstallRequested { package_version } => {
                assert_eq!(Some(package_version), there.as_ref(), "{records:?}");
            }
            AppsEvent::Uninstalled => there = None,
            AppsEvent::InstallRequested {
                package_version, ..
            } => {
                there = Some(package_version.clone());
            }
            _ => {}
        }
    }
    let left = apps.installed().await.unwrap();
    assert_eq!(
        left.first().map(|app| app.package_version.clone()),
        there,
        "{records:?}"
    );
}

#[tokio::test]
async fn a_package_outside_the_profile_is_too_large() {
    let (_folder, apps, _audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    let big = edited(
        &starter.package,
        &vec![b'a'; nessa_app_package::MAX_PACKAGE_BYTES],
    );
    assert_eq!(apps.review(&big).await, Err(AppsError::PackageTooLarge));
}

#[tokio::test]
async fn no_more_apps_install_than_the_list_can_hold() {
    let (_folder, apps, audit) = apps();
    let mut installed = 0;
    while installed < nessa_installed_apps::application::MAX_INSTALLED_APPS {
        let starter = apps
            .starter(format!("app-{installed}"), "1.0.0".into(), None)
            .await
            .unwrap();
        let recorded = events(&audit).len();
        match apps
            .install(
                owner(),
                format!("r{installed}"),
                &starter.package,
                &starter.review.digest,
                SetupChoice::default(),
            )
            .await
        {
            Ok(_) => installed += 1,
            Err(error) => {
                assert_eq!(error, AppsError::LimitReached);
                assert_eq!(events(&audit).len(), recorded);
                break;
            }
        }
    }
    assert!(installed > 0);
    let recorded = events(&audit).len();
    let one_more = apps
        .starter("one-more".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    assert_eq!(
        apps.install(
            owner(),
            "past".into(),
            &one_more.package,
            &one_more.review.digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::LimitReached)
    );
    assert_eq!(
        events(&audit).len(),
        recorded,
        "nothing was asked of the store"
    );
    assert_eq!(apps.installed().await.unwrap().len(), installed);
    let first = apps
        .starter("app-0".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    assert!(apps
        .install(
            owner(),
            "r0".into(),
            &first.package,
            &first.review.digest,
            SetupChoice::default()
        )
        .await
        .is_ok());
}

struct Principals;

impl AppCredentials for Principals {
    fn verify_app<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::InvalidCredential) })
    }
    fn read_app<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::InvalidCredential) })
    }

    fn live_app<'a>(
        &'a self,
        _: &'a nessa_auth_ports::domain::OrganizationId,
        _: &'a nessa_auth_ports::domain::PrincipalId,
        _: u64,
    ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
        Box::pin(async { Ok(None) })
    }
}

impl AppCredentialAuthority for Principals {
    fn issue<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: String,
        _: ExtensionAppId,
        _: AppRights,
    ) -> PortFuture<'a, IssuedAppCredential, CredentialRefusal> {
        Box::pin(async { Err(CredentialRefusal::Unavailable) })
    }
    fn revoke_all<'a>(
        &'a self,
        _: String,
        _: String,
        _: String,
        _: ExtensionAppId,
    ) -> PortFuture<'a, usize, CredentialRefusal> {
        Box::pin(async { Ok(1) })
    }
    fn sessions(&self) -> &dyn AppCredentials {
        self
    }
    fn principal(
        &self,
        owner: &AppsCaller,
        app: &ExtensionAppId,
    ) -> Result<String, CredentialRefusal> {
        Ok(format!("app:{}:{}", owner.principal_id, app.as_str()))
    }
    fn person(&self) -> Result<String, CredentialRefusal> {
        Ok("owner".into())
    }
}

#[derive(Default)]
struct Chats {
    held: Mutex<Vec<(String, String, bool)>>,
    asked: Mutex<Vec<(AppActor, &'static str)>>,
    fenced: Mutex<Vec<String>>,
    fails: Mutex<bool>,
    partway: Mutex<bool>,
    removed: Mutex<Vec<(String, String)>>,
}

impl Chats {
    fn hold(&self, principal: &str, conversation: &str, running: bool) {
        self.held
            .lock()
            .unwrap()
            .push((principal.into(), conversation.into(), running));
    }
    fn of(&self, principal: &str) -> Vec<(String, bool)> {
        self.held
            .lock()
            .unwrap()
            .iter()
            .filter(|(owner, _, _)| owner == principal)
            .map(|(_, conversation, running)| (conversation.clone(), *running))
            .collect()
    }
    fn is_fenced(&self, principal: &str) -> bool {
        self.fenced.lock().unwrap().iter().any(|p| p == principal)
    }
    fn ask(&self, app: &AppActor, what: &'static str) -> Result<(), ConversationsUnavailable> {
        self.asked.lock().unwrap().push((app.clone(), what));
        if *self.fails.lock().unwrap() {
            return Err(ConversationsUnavailable);
        }
        Ok(())
    }
}

impl AppConversations for Chats {
    fn activity<'a>(
        &'a self,
        app: &'a AppActor,
    ) -> PortFuture<'a, AppActivity, ConversationsUnavailable> {
        let held = self.of(&app.principal_id);
        let fails = *self.fails.lock().unwrap();
        Box::pin(async move {
            if fails {
                return Err(ConversationsUnavailable);
            }
            Ok(AppActivity {
                conversations: held.len() as u64,
                running: held.iter().filter(|(_, running)| *running).count() as u64,
            })
        })
    }
    fn fence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        let asked = self.ask(app, "fence");
        if asked.is_ok() {
            self.fenced.lock().unwrap().push(app.principal_id.clone());
        }
        Box::pin(async move { asked })
    }
    fn unfence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        let asked = self.ask(app, "unfence");
        if asked.is_ok() {
            self.fenced
                .lock()
                .unwrap()
                .retain(|principal| *principal != app.principal_id);
        }
        Box::pin(async move { asked })
    }
    fn stop_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        let ran = self.ask(app, "stop").and_then(|()| {
            self.act(
                app,
                |held, conversation| {
                    let running = held.iter_mut().find(|(owner, id, running)| {
                        *owner == app.principal_id && id == conversation && *running
                    });
                    if let Some((_, _, running)) = running {
                        *running = false;
                    }
                },
                |(_, _, running)| *running,
            )
        });
        Box::pin(async move { ran })
    }
    fn erase_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        let ran = self.ask(app, "erase").and_then(|()| {
            self.act(
                app,
                |held, conversation| {
                    held.retain(|(owner, id, _)| {
                        !(*owner == app.principal_id && id == conversation)
                    });
                },
                |_| true,
            )
        });
        Box::pin(async move { ran })
    }
    fn remove_project<'a>(
        &'a self,
        _: &'a AppsCaller,
        app: &'a AppActor,
        _: String,
        project: String,
    ) -> PortFuture<'a, u64, ConversationsUnavailable> {
        let asked = self.ask(app, "remove_project");
        if asked.is_ok() {
            self.removed
                .lock()
                .unwrap()
                .push((app.principal_id.clone(), project));
        }
        Box::pin(async move { asked.map(|()| 0) })
    }
}

impl Chats {
    fn act(
        &self,
        app: &AppActor,
        one: impl Fn(&mut Vec<(String, String, bool)>, &str),
        picks: impl Fn(&(String, String, bool)) -> bool,
    ) -> Result<u64, ConversationsUnavailable> {
        let partway = std::mem::take(&mut *self.partway.lock().unwrap());
        let mut held = self.held.lock().unwrap();
        let picked: Vec<String> = held
            .iter()
            .filter(|chat| chat.0 == app.principal_id && picks(chat))
            .map(|(_, id, _)| id.clone())
            .collect();
        let mut done = 0;
        for conversation in picked {
            one(&mut held, &conversation);
            done += 1;
            if partway {
                return Err(ConversationsUnavailable);
            }
        }
        Ok(done)
    }
}

fn apps_with_credentials() -> (tempfile::TempDir, InstalledApps, Arc<Kept>) {
    let (folder, apps, audit) = apps();
    (folder, apps.with_credentials(Arc::new(Principals)), audit)
}

async fn install(apps: &InstalledApps, name: &str) {
    let starter = apps
        .starter(name.into(), "1.0.0".into(), None)
        .await
        .unwrap();
    apps.install(
        owner(),
        format!("install-{name}"),
        &starter.package,
        &starter.review.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn the_owner_sees_and_stops_only_each_apps_own_conversations() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "calendar").await;
    install(&apps, "notes").await;
    let chats = Chats::default();
    chats.hold("app:owner:calendar", "c1", true);
    chats.hold("app:owner:calendar", "c2", false);
    chats.hold("app:owner:notes", "n1", true);
    chats.hold("owner", "mine", true);
    let listed = apps.installed().await.unwrap();
    assert_eq!(
        apps.activity(&owner(), Some(&chats), &listed).await,
        [
            Some(AppActivity {
                conversations: 2,
                running: 1
            }),
            Some(AppActivity {
                conversations: 1,
                running: 1
            }),
        ]
    );
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s1".into(), id("calendar"))
            .await,
        Ok(1)
    );
    assert_eq!(
        chats.of("app:owner:calendar"),
        [("c1".into(), false), ("c2".into(), false)]
    );
    assert_eq!(chats.of("app:owner:notes"), [("n1".into(), true)]);
    assert_eq!(chats.of("owner"), [("mine".into(), true)]);
    let (actor, _) = chats.asked.lock().unwrap()[0].clone();
    assert_eq!(
        actor,
        AppActor {
            organization_id: "org".into(),
            principal_id: "app:owner:calendar".into(),
            acts_for: "owner".into(),
            surface_id: "desktop".into(),
        }
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::ConversationsStopped)
    );
    assert!(!chats.is_fenced("app:owner:calendar"));
    let recorded = events(&audit).len();
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s2".into(), id("calendar"))
            .await,
        Ok(0)
    );
    assert_eq!(events(&audit).len(), recorded + 1);
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s3".into(), id("maps"))
            .await,
        Err(AppsError::NotInstalled)
    );
    *chats.fails.lock().unwrap() = true;
    assert_eq!(
        apps.activity(&owner(), Some(&chats), &listed).await,
        [None, None]
    );
}

#[tokio::test]
async fn revoking_an_app_stops_what_it_left_running() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    assert_eq!(
        apps.revoke_credentials(owner(), Some(&chats), "r1".into(), id("notes"))
            .await,
        Ok(1)
    );
    assert_eq!(chats.of("app:owner:notes"), [("n1".into(), false)]);
    let asked: Vec<_> = chats
        .asked
        .lock()
        .unwrap()
        .iter()
        .map(|(_, what)| *what)
        .collect();
    assert_eq!(asked, ["fence", "stop"]);
    assert!(chats.is_fenced("app:owner:notes"));
    assert_eq!(
        events(&audit)[events(&audit).len() - 2..],
        [
            AppsEvent::CredentialsRevoked { revoked: 1 },
            AppsEvent::ConversationsStopped,
        ]
    );
}

#[tokio::test]
async fn a_revocation_that_cannot_be_recorded_still_stops_what_the_app_left_running() {
    for uninstall in [false, true] {
        let (_folder, apps, audit) = apps_with_credentials();
        install(&apps, "notes").await;
        let chats = Chats::default();
        chats.hold("app:owner:notes", "n1", true);
        *audit.refuse_from.lock().unwrap() = Some(events(&audit).len());
        let answered = if uninstall {
            apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
                .await
                .map(|_| ())
        } else {
            apps.revoke_credentials(owner(), Some(&chats), "r1".into(), id("notes"))
                .await
                .map(|_| ())
        };
        assert_eq!(answered, Err(AppsError::AuditUnavailable));
        assert!(chats.is_fenced("app:owner:notes"));
        if uninstall {
            assert!(chats.of("app:owner:notes").is_empty());
        } else {
            assert_eq!(chats.of("app:owner:notes"), [("n1".into(), false)]);
        }
    }
}

#[tokio::test]
async fn a_record_lost_is_written_by_the_retry() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    *audit.refuse_from.lock().unwrap() = Some(events(&audit).len());
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s1".into(), id("notes"))
            .await,
        Err(AppsError::AuditUnavailable)
    );
    assert_eq!(chats.of("app:owner:notes"), [("n1".into(), false)]);
    *audit.refuse_from.lock().unwrap() = None;
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s1".into(), id("notes"))
            .await,
        Ok(0)
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::ConversationsStopped)
    );

    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", false);
    *audit.refuse_from.lock().unwrap() = Some(events(&audit).len() + 1);
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await
            .map(|_| ()),
        Err(AppsError::AuditUnavailable)
    );
    assert!(chats.of("app:owner:notes").is_empty());
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    *audit.refuse_from.lock().unwrap() = None;
    apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
        .await
        .unwrap();
    assert!(events(&audit).contains(&AppsEvent::ConversationsErased));
}

#[tokio::test]
async fn a_cleanup_that_fails_partway_is_finished_by_the_retry() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    chats.hold("app:owner:notes", "n2", true);
    *chats.partway.lock().unwrap() = true;
    let recorded = events(&audit).len();
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s1".into(), id("notes"))
            .await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(events(&audit).len(), recorded);
    assert_eq!(
        apps.stop(owner(), Some(&chats), "s1".into(), id("notes"))
            .await,
        Ok(1)
    );
    assert_eq!(
        events(&audit)[recorded..],
        [AppsEvent::ConversationsStopped]
    );

    *chats.partway.lock().unwrap() = true;
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await
            .map(|_| ()),
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(chats.of("app:owner:notes").len(), 1);
    apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
        .await
        .unwrap();
    assert!(chats.of("app:owner:notes").is_empty());
    assert!(events(&audit).contains(&AppsEvent::ConversationsErased));
}

#[tokio::test]
async fn uninstalling_an_app_deletes_its_conversations_before_it_goes() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    install(&apps, "calendar").await;
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    chats.hold("app:owner:notes", "n2", false);
    chats.hold("app:owner:calendar", "c1", false);
    *chats.fails.lock().unwrap() = true;
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(apps.installed().await.unwrap().len(), 2);
    *chats.fails.lock().unwrap() = false;
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await,
        Ok("notes".into())
    );
    assert!(chats.of("app:owner:notes").is_empty());
    assert_eq!(chats.of("app:owner:calendar"), [("c1".into(), false)]);
    let recorded = events(&audit);
    assert_eq!(
        recorded[recorded.len() - 4..],
        [
            AppsEvent::CredentialsRevoked { revoked: 1 },
            AppsEvent::ConversationsErased,
            AppsEvent::UninstallRequested {
                package_version: "1.0.0".into()
            },
            AppsEvent::Uninstalled,
        ]
    );
}

#[tokio::test]
async fn a_published_page_becomes_a_static_app_within_the_profile() {
    let (_folder, apps, _audit) = apps();
    let page = format!(
        "<!doctype html><title>Report</title>{}",
        "x".repeat(512 * 1024)
    );
    let checked = apps
        .page_starter("report".into(), "1.0.0".into(), page.as_bytes())
        .await
        .unwrap();
    assert_eq!(
        apps.review(&checked.package).await,
        Ok(checked.review.clone())
    );
    assert!(checked.review.server.is_none());
    assert_eq!(
        apps.install(
            owner(),
            "r".into(),
            &checked.package,
            &checked.review.digest,
            SetupChoice::default()
        )
        .await
        .map(|app| app.app_id),
        Ok("report".to_owned())
    );
    let read = apps
        .read(ExtensionAppId::new("report").unwrap())
        .await
        .unwrap();
    assert_eq!(read.review, checked.review);
    assert_eq!(
        apps.page_starter(
            "report".into(),
            "1.0.0".into(),
            &vec![b'a'; nessa_app_package::MAX_PACKAGE_BYTES]
        )
        .await
        .map(|checked| checked.review),
        Err(AppsError::PackageTooLarge)
    );
}

#[tokio::test]
async fn set_mounted_audits_before_mutation_and_refuses_unknown_apps() {
    let (_folder, apps, audit) = apps();
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    apps.install(
        owner(),
        "r1".into(),
        &starter.package,
        &starter.review.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();

    assert_eq!(
        apps.set_mounted(owner(), "m0".into(), id("missing"), true)
            .await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(events(&audit).len(), 2);

    *audit.refuse_from.lock().unwrap() = Some(2);
    assert_eq!(
        apps.set_mounted(owner(), "m-refused".into(), id("notes"), true)
            .await,
        Err(AppsError::AuditUnavailable)
    );
    *audit.refuse_from.lock().unwrap() = None;
    assert!(!apps.installed().await.unwrap()[0].mounted_sidebar);

    let pinned = apps
        .set_mounted(owner(), "m1".into(), id("notes"), true)
        .await
        .unwrap();
    assert!(pinned.mounted_sidebar);
    assert_eq!(
        events(&audit)[2..],
        [
            AppsEvent::MountChangeRequested {
                before: false,
                sidebar: true,
            },
            AppsEvent::MountChanged {
                before: false,
                sidebar: true,
            },
        ]
    );

    let retried = apps
        .install(
            owner(),
            "r1-retry".into(),
            &starter.package,
            &starter.review.digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    assert!(retried.mounted_sidebar);

    let unpinned = apps
        .set_mounted(owner(), "m2".into(), id("notes"), false)
        .await
        .unwrap();
    assert!(!unpinned.mounted_sidebar);
    assert_eq!(
        events(&audit)[5..],
        [
            AppsEvent::MountChangeRequested {
                before: true,
                sidebar: false,
            },
            AppsEvent::MountChanged {
                before: true,
                sidebar: false,
            },
        ]
    );
}

#[derive(Default)]
struct Rooms {
    made: Mutex<Vec<(&'static str, String, String)>>,
    project_fails: Mutex<bool>,
}

impl AppProjects for Rooms {
    fn make_project<'a>(
        &'a self,
        owner: &'a AppsCaller,
        _: &'a AppActor,
        request_id: String,
        _: String,
    ) -> PortFuture<'a, String, ConversationsUnavailable> {
        let fails = *self.project_fails.lock().unwrap();
        self.made
            .lock()
            .unwrap()
            .push(("project", request_id, owner.principal_id.clone()));
        Box::pin(async move {
            if fails {
                return Err(ConversationsUnavailable);
            }
            Ok("ch_aaaaaaaaaa".to_owned())
        })
    }
}

fn setup_records(audit: &Kept) -> Vec<AppsRecord> {
    audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| matches!(record.event, AppsEvent::SetupStepped { .. }))
        .cloned()
        .collect()
}

#[tokio::test]
async fn spec_plugin_013_setup_records_each_step_under_its_install_and_goes_live() {
    use nessa_apps_core::setup::SetupStep;
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let rooms = Rooms::default();
    let setup = apps.set_up(&owner(), &rooms, &id("notes")).await.unwrap();
    assert_eq!(setup.step, SetupStep::Live);
    assert_eq!(setup.project_id.as_deref(), Some("ch_aaaaaaaaaa"));
    let steps: Vec<(SetupStep, Option<String>, String)> = setup_records(&audit)
        .into_iter()
        .map(|record| match record.event {
            AppsEvent::SetupStepped { step, made } => (step, made, record.operation_id),
            _ => unreachable!(),
        })
        .collect();
    let install_id = setup.install_id.clone();
    assert_eq!(
        steps,
        vec![
            (
                SetupStep::Project,
                Some("ch_aaaaaaaaaa".into()),
                install_id.clone()
            ),
            (SetupStep::Live, None, install_id.clone()),
        ]
    );
    let made = rooms.made.lock().unwrap().clone();
    assert_eq!(
        made,
        vec![("project", format!("{install_id}:project"), "owner".into())]
    );
}

#[tokio::test]
async fn spec_plugin_013_a_request_never_sets_up_the_install_that_replaced_its_own() {
    use nessa_apps_core::setup::SetupStep;
    let (_folder, apps, _audit) = apps_with_credentials();
    let first = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    let (_, made) = apps
        .install_new(
            owner(),
            "install-first".into(),
            &first.package,
            &first.review.digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    let made = made.expect("a new install names its row");
    apps.uninstall(owner(), None, "u1".into(), id("notes"))
        .await
        .unwrap();
    let second = apps
        .starter("notes".into(), "1.0.1".into(), None)
        .await
        .unwrap();
    let (_, replaced) = apps
        .install_new(
            owner(),
            "install-second".into(),
            &second.package,
            &second.review.digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    assert_ne!(replaced.as_deref(), Some(made.as_str()));

    let rooms = Rooms::default();
    assert_eq!(
        apps.set_up_install(&owner(), &rooms, &id("notes"), Some(&made))
            .await,
        Err(AppsError::NotInstalled)
    );
    assert!(rooms.made.lock().unwrap().is_empty());
    assert_eq!(
        apps.read_setup(&id("notes")).await.unwrap().step,
        SetupStep::Row
    );
    let setup = apps
        .set_up_install(&owner(), &rooms, &id("notes"), replaced.as_deref())
        .await
        .unwrap();
    assert_eq!(setup.step, SetupStep::Live);
}

#[tokio::test]
async fn spec_plugin_013_a_step_whose_record_cannot_be_kept_is_not_kept_and_the_retry_finishes() {
    use nessa_apps_core::setup::SetupStep;
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let kept = audit.records.lock().unwrap().len();
    *audit.refuse_from.lock().unwrap() = Some(kept);
    let rooms = Rooms::default();
    assert_eq!(
        apps.set_up(&owner(), &rooms, &id("notes")).await,
        Err(AppsError::AuditUnavailable)
    );
    let held = apps.read_setup(&id("notes")).await.unwrap();
    assert_eq!(held.step, SetupStep::Row);
    assert_eq!(held.project_id, None);

    *audit.refuse_from.lock().unwrap() = None;
    let setup = apps.set_up(&owner(), &rooms, &id("notes")).await.unwrap();
    assert_eq!(setup.step, SetupStep::Live);
    let projects: Vec<String> = rooms
        .made
        .lock()
        .unwrap()
        .iter()
        .filter(|(what, _, _)| *what == "project")
        .map(|(_, request, _)| request.clone())
        .collect();
    assert_eq!(projects.len(), 2);
    assert_eq!(projects[0], projects[1]);
}

#[tokio::test]
async fn spec_plugin_013_a_failed_project_keeps_the_install_at_its_first_step_and_the_retry_resumes(
) {
    use nessa_apps_core::setup::SetupStep;
    let (_folder, apps, _audit) = apps_with_credentials();
    install(&apps, "notes").await;
    let rooms = Rooms::default();
    *rooms.project_fails.lock().unwrap() = true;
    assert_eq!(
        apps.set_up(&owner(), &rooms, &id("notes")).await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(
        apps.read_setup(&id("notes")).await.unwrap().step,
        SetupStep::Row
    );
    *rooms.project_fails.lock().unwrap() = false;
    let setup = apps.set_up(&owner(), &rooms, &id("notes")).await.unwrap();
    assert_eq!(setup.step, SetupStep::Live);
    let made = rooms.made.lock().unwrap();
    let requests: Vec<&String> = made.iter().map(|(_, request, _)| request).collect();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0], requests[1]);
}

struct Ticks(Mutex<u64>);

impl nessa_auth_ports::application::ports::Clock for Ticks {
    fn unix_milliseconds(&self) -> u64 {
        let mut now = self.0.lock().unwrap();
        *now += 1;
        *now
    }
}

#[test]
fn spec_plugin_014_a_retried_setup_step_finds_its_record_and_nothing_else_does() {
    use nessa_apps_core::setup::SetupStep;
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let audit = nessa_gateway_work::installed_apps::DurableAppsAudit::new(
        root.join("audit"),
        Arc::new(Ticks(Mutex::new(0))),
    );
    let step = |caller: AppsCaller, made: &str| AppsRecord {
        operation_id: "install-1".into(),
        request_id: "install-1".into(),
        app_id: "notes".into(),
        caller,
        cause: AppsCause::CallerRequested,
        event: AppsEvent::SetupStepped {
            step: SetupStep::Project,
            made: Some(made.into()),
        },
    };
    audit.record(&step(owner(), "ch_aaaaaaaaaa")).unwrap();
    let other_window = AppsCaller {
        credential_id: "phone".into(),
        ..owner()
    };
    audit.record(&step(other_window, "ch_aaaaaaaaaa")).unwrap();
    assert_eq!(
        audit.record(&step(owner(), "ch_bbbbbbbbbb")),
        Err(AuditUnavailable)
    );
    let someone_else = AppsCaller {
        principal_id: "someone".into(),
        ..owner()
    };
    assert_eq!(
        audit.record(&step(someone_else, "ch_aaaaaaaaaa")),
        Err(AuditUnavailable)
    );
    let installed = AppsRecord {
        operation_id: "op".into(),
        request_id: "r".into(),
        app_id: "notes".into(),
        caller: owner(),
        cause: AppsCause::CallerRequested,
        event: AppsEvent::Installed { digest: "d".into() },
    };
    audit.record(&installed).unwrap();
    assert_eq!(audit.record(&installed), Err(AuditUnavailable));
}

#[tokio::test]
async fn spec_plugin_011_uninstall_removes_the_apps_project_before_it_goes() {
    let (_folder, apps, audit) = apps_with_credentials();
    install(&apps, "notes").await;
    apps.set_up(&owner(), &Rooms::default(), &id("notes"))
        .await
        .unwrap();
    let chats = Chats::default();
    *chats.fails.lock().unwrap() = true;
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    *chats.fails.lock().unwrap() = false;
    apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
        .await
        .unwrap();
    assert_eq!(
        *chats.removed.lock().unwrap(),
        [("app:owner:notes".to_owned(), "ch_aaaaaaaaaa".to_owned())]
    );
    let recorded = events(&audit);
    assert_eq!(
        recorded[recorded.len() - 4..],
        [
            AppsEvent::ConversationsErased,
            AppsEvent::ProjectRemoved {
                project: "ch_aaaaaaaaaa".into(),
                chats: 0
            },
            AppsEvent::UninstallRequested {
                package_version: "1.0.0".into()
            },
            AppsEvent::Uninstalled,
        ]
    );
}

fn sourced(package: &InlinePackage, source: &str) -> InlinePackage {
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&STANDARD.decode(&package.manifest_base64).unwrap()).unwrap();
    manifest["source"] = source.into();
    InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: package.assets.clone(),
    }
}

async fn from_source(
    apps: &InstalledApps,
    name: &str,
    version: &str,
    source: &str,
) -> (InlinePackage, String) {
    let starter = apps
        .starter(name.into(), version.into(), None)
        .await
        .unwrap();
    let package = sourced(&starter.package, source);
    let digest = apps.review(&package).await.unwrap().digest;
    (package, digest)
}

async fn install_from(apps: &InstalledApps, package: &InlinePackage, digest: &str) {
    apps.install(
        owner(),
        format!("install-{digest}"),
        package,
        digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
}

async fn approve(
    apps: &InstalledApps,
    request_id: String,
    package: &InlinePackage,
) -> Result<bool, AppsError> {
    let review = apps.review(package).await.unwrap();
    apps.approve_version(
        owner(),
        request_id,
        id(&review.app_id),
        review.digest,
        ApprovalChange::Approve(package.clone()),
    )
    .await
}

async fn withdraw(
    apps: &InstalledApps,
    request_id: String,
    digest: &str,
) -> Result<bool, AppsError> {
    apps.approve_version(
        owner(),
        request_id,
        id("notes"),
        digest.to_owned(),
        ApprovalChange::Withdraw,
    )
    .await
}

fn source(text: &str) -> nessa_apps_core::source::AppSource {
    nessa_apps_core::source::AppSource::new(text).unwrap()
}

#[tokio::test]
async fn spec_plugin_006_team_approves_version() {
    use nessa_apps_core::update::VersionTrust;
    let (_folder, apps, audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    let (next, next_digest) = from_source(&apps, "notes", "1.1.0", "apps.example.com").await;
    assert_eq!(
        apps.review(&package).await.unwrap().trust,
        VersionTrust::Local
    );
    assert_eq!(approve(&apps, "a1".into(), &package).await, Ok(true));
    assert_eq!(
        apps.review(&package).await.unwrap().trust,
        VersionTrust::ApprovedByTeam
    );
    assert_eq!(
        apps.review(&next).await.unwrap().trust,
        VersionTrust::Local,
        "an approval names one version's bytes"
    );
    assert_eq!(
        approve(&apps, "a1".into(), &package).await,
        Ok(false),
        "approving again changes nothing"
    );
    assert_eq!(
        events(&audit),
        vec![
            AppsEvent::ApprovalChangeRequested {
                digest: digest.clone(),
                before: false,
                approved: true,
            },
            AppsEvent::ApprovalChanged {
                digest: digest.clone(),
                before: false,
                approved: true,
            },
            AppsEvent::ApprovalChangeRequested {
                digest: digest.clone(),
                before: true,
                approved: true,
            },
            AppsEvent::ApprovalChanged {
                digest: digest.clone(),
                before: true,
                approved: true,
            },
        ]
    );
    let first = audit.records.lock().unwrap()[0].clone();
    assert_eq!(
        (
            first.app_id.as_str(),
            first.request_id.as_str(),
            first.caller,
            first.cause
        ),
        ("notes", "a1", owner(), AppsCause::CallerRequested)
    );
    install_from(&apps, &package, &digest).await;
    assert!(events(&audit).contains(&AppsEvent::InstallRequested {
        digest: digest.clone(),
        package_version: "1.0.0".into(),
        trust: "team",
        turned_off: vec![],
        sidebar: false,
    }));
    assert_eq!(withdraw(&apps, "a2".into(), &digest).await, Ok(true));
    assert_eq!(
        apps.review(&package).await.unwrap().trust,
        VersionTrust::Local
    );
    assert_eq!(apps.review(&next).await.unwrap().digest, next_digest);
}

#[tokio::test]
async fn spec_plugin_006_approvals_past_the_bound_are_refused_and_recorded() {
    let (_folder, apps, audit) = apps_with(listing_fits, |_| true);
    for index in 0..nessa_app_package::MAX_APPROVED_VERSIONS {
        let (package, _) = version_of(
            &apps,
            &format!("1.0.{index}"),
            &[],
            &[],
            Some("apps.example.com"),
        )
        .await;
        approve(&apps, format!("a{index}"), &package).await.unwrap();
    }
    let (past, past_digest) = version_of(&apps, "2.0.0", &[], &[], Some("apps.example.com")).await;
    assert_eq!(
        approve(&apps, "past".into(), &past).await,
        Err(AppsError::TeamRulesFull)
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::ApprovalChangeFailed {
            digest: past_digest,
            before: false,
            approved: true,
            reason: "team_rules_full",
        })
    );
}

#[tokio::test]
async fn spec_plugin_006_team_blocks_domain() {
    use nessa_apps_core::update::VersionTrust;
    let (_folder, apps, audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "eu.apps.example.com").await;
    approve(&apps, "a1".into(), &package).await.unwrap();
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
            .await,
        Ok(vec![])
    );
    assert_eq!(
        apps.review(&package).await.unwrap().trust,
        VersionTrust::Blocked,
        "a block covers every domain under it, and beats an approval"
    );
    let recorded = events(&audit).len();
    assert_eq!(
        apps.install(
            owner(),
            "i1".into(),
            &package,
            &digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::Blocked)
    );
    assert_eq!(
        events(&audit).len(),
        recorded,
        "a blocked version is refused before anything is recorded"
    );
    assert!(apps.installed().await.unwrap().is_empty());
    let (lookalike, lookalike_digest) =
        from_source(&apps, "calendar", "1.0.0", "badexample.com").await;
    install_from(&apps, &lookalike, &lookalike_digest).await;
    let local = apps
        .starter("todo".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    install_from(&apps, &local.package, &local.review.digest).await;
    assert_eq!(apps.installed().await.unwrap().len(), 2);
    assert_eq!(
        apps.block_source(owner(), None, "b2".into(), source("example.com"), false)
            .await,
        Ok(vec![])
    );
    install_from(&apps, &package, &digest).await;
    let blocks: Vec<AppsEvent> = events(&audit)
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppsEvent::SourceBlockRequested { .. } | AppsEvent::SourceBlockChanged { .. }
            )
        })
        .collect();
    assert_eq!(
        blocks,
        vec![
            AppsEvent::SourceBlockRequested {
                source: "example.com".into(),
                before: false,
                blocked: true,
            },
            AppsEvent::SourceBlockChanged {
                source: "example.com".into(),
                before: false,
                blocked: true,
                ended: vec![],
            },
            AppsEvent::SourceBlockRequested {
                source: "example.com".into(),
                before: true,
                blocked: false,
            },
            AppsEvent::SourceBlockChanged {
                source: "example.com".into(),
                before: true,
                blocked: false,
                ended: vec![],
            },
        ]
    );
}

#[tokio::test]
async fn spec_plugin_006_block_ends_live_app() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    install(&apps, "calendar").await;
    for app in ["notes", "calendar"] {
        apps.set_up(&owner(), &Rooms::default(), &id(app))
            .await
            .unwrap();
    }
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    chats.hold("app:owner:calendar", "c1", true);
    *chats.fails.lock().unwrap() = true;
    assert_eq!(
        apps.block_source(
            owner(),
            Some(&chats),
            "b1".into(),
            source("example.com"),
            true
        )
        .await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::SourceBlockFailed {
            source: "example.com".into(),
            before: false,
            blocked: true,
            stored: true,
            ended: vec![],
            failed: vec!["notes".into()],
            reason: "conversations_unavailable",
        })
    );
    assert_eq!(apps.installed().await.unwrap().len(), 2);
    assert_eq!(
        apps.set_up(&owner(), &Rooms::default(), &id("notes")).await,
        Err(AppsError::Blocked),
        "an app its block has not yet ended is refused"
    );
    *chats.fails.lock().unwrap() = false;
    let from = audit.records.lock().unwrap().len();
    assert_eq!(
        apps.block_source(
            owner(),
            Some(&chats),
            "b1".into(),
            source("example.com"),
            true
        )
        .await,
        Ok(vec!["notes".to_owned()])
    );
    assert!(chats.of("app:owner:notes").is_empty());
    assert_eq!(chats.of("app:owner:calendar"), [("c1".into(), true)]);
    assert_eq!(
        *chats.removed.lock().unwrap(),
        [("app:owner:notes".to_owned(), "ch_aaaaaaaaaa".to_owned())]
    );
    let listed: Vec<String> = apps
        .installed()
        .await
        .unwrap()
        .into_iter()
        .map(|app| app.app_id)
        .collect();
    assert_eq!(listed, ["calendar"]);
    let records: Vec<AppsRecord> = audit.records.lock().unwrap()[from..].to_vec();
    let blocked = AppsCause::SourceBlocked {
        source: source("example.com"),
    };
    let teardown: Vec<AppsEvent> = records
        .iter()
        .filter(|record| record.app_id == "notes")
        .map(|record| {
            assert_eq!(record.cause, blocked);
            assert_eq!(record.caller, owner());
            assert_eq!(record.request_id, "b1");
            record.event.clone()
        })
        .collect();
    assert_eq!(
        teardown,
        vec![
            AppsEvent::CredentialsRevoked { revoked: 1 },
            AppsEvent::ConversationsErased,
            AppsEvent::ProjectRemoved {
                project: "ch_aaaaaaaaaa".into(),
                chats: 0
            },
            AppsEvent::UninstallRequested {
                package_version: "1.0.0".into()
            },
            AppsEvent::Uninstalled,
        ]
    );
    assert_eq!(
        records
            .last()
            .map(|record| (&record.event, record.cause.clone())),
        Some((
            &AppsEvent::SourceBlockChanged {
                source: "example.com".into(),
                before: true,
                blocked: true,
                ended: vec!["notes".into()],
            },
            AppsCause::CallerRequested
        ))
    );
    assert_eq!(
        apps.install(
            owner(),
            "again".into(),
            &package,
            &digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::Blocked)
    );
}

#[derive(Default)]
struct Receipts {
    live: Mutex<Vec<String>>,
    receipts: Mutex<Vec<(String, String)>>,
    asked: Mutex<Vec<(String, String)>>,
    lose_answer_for: Mutex<Option<String>>,
}

impl Receipts {
    fn holding(apps: &[&str]) -> Arc<Self> {
        let receipts = Self::default();
        *receipts.live.lock().unwrap() = apps.iter().map(|app| (*app).to_owned()).collect();
        Arc::new(receipts)
    }
    fn keys_for(&self, app: &str) -> Vec<String> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, held)| held == app)
            .map(|(key, _)| key.clone())
            .collect()
    }
}

impl AppCredentials for Receipts {
    fn verify_app<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::InvalidCredential) })
    }
    fn read_app<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::InvalidCredential) })
    }

    fn live_app<'a>(
        &'a self,
        _: &'a nessa_auth_ports::domain::OrganizationId,
        _: &'a nessa_auth_ports::domain::PrincipalId,
        _: u64,
    ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
        Box::pin(async { Ok(None) })
    }
}

impl AppCredentialAuthority for Receipts {
    fn issue<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: String,
        _: ExtensionAppId,
        _: AppRights,
    ) -> PortFuture<'a, IssuedAppCredential, CredentialRefusal> {
        Box::pin(async { Err(CredentialRefusal::Unavailable) })
    }
    fn revoke_all<'a>(
        &'a self,
        _: String,
        _: String,
        key: String,
        app: ExtensionAppId,
    ) -> PortFuture<'a, usize, CredentialRefusal> {
        let app = app.as_str().to_owned();
        self.asked.lock().unwrap().push((key.clone(), app.clone()));
        let mut receipts = self.receipts.lock().unwrap();
        let answer = match receipts.iter().find(|(held, _)| *held == key) {
            Some((_, revoked)) if *revoked == app => Ok(1),
            Some(_) => Err(CredentialRefusal::Conflict),
            None => {
                let mut live = self.live.lock().unwrap();
                match live.iter().position(|held| *held == app) {
                    Some(index) => {
                        live.remove(index);
                        receipts.push((key, app.clone()));
                        Ok(1)
                    }
                    None => Ok(0),
                }
            }
        };
        let lost = self.lose_answer_for.lock().unwrap().as_deref() == Some(app.as_str());
        Box::pin(async move {
            if lost {
                return Err(CredentialRefusal::Unavailable);
            }
            answer
        })
    }
    fn sessions(&self) -> &dyn AppCredentials {
        self
    }
    fn principal(
        &self,
        owner: &AppsCaller,
        app: &ExtensionAppId,
    ) -> Result<String, CredentialRefusal> {
        Ok(format!("app:{}:{}", owner.principal_id, app.as_str()))
    }
    fn person(&self) -> Result<String, CredentialRefusal> {
        Ok("owner".into())
    }
}

async fn two_sourced_apps(apps: &InstalledApps) {
    let (notes, notes_digest) = from_source(apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(apps, &notes, &notes_digest).await;
    let (calendar, calendar_digest) =
        from_source(apps, "calendar", "1.0.0", "eu.example.com").await;
    install_from(apps, &calendar, &calendar_digest).await;
}

#[tokio::test]
async fn spec_plugin_006_block_revokes_each_app_under_its_own_key() {
    let (_folder, apps, audit) = apps();
    let credentials = Receipts::holding(&["calendar", "notes"]);
    let apps = apps.with_credentials(credentials.clone());
    two_sourced_apps(&apps).await;
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
            .await,
        Ok(vec!["calendar".to_owned(), "notes".to_owned()])
    );
    let calendar = credentials.keys_for("calendar");
    let notes = credentials.keys_for("notes");
    assert_eq!((calendar.len(), notes.len()), (1, 1));
    assert_ne!(calendar[0], notes[0]);
    for key in [&calendar[0], &notes[0]] {
        assert_ne!(key, "b1");
        assert!(key.len() <= 200);
    }
    assert!(credentials.live.lock().unwrap().is_empty());
    let revoked: Vec<(String, String)> = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| matches!(record.event, AppsEvent::CredentialsRevoked { revoked: 1 }))
        .map(|record| (record.app_id.clone(), record.request_id.clone()))
        .collect();
    assert_eq!(
        revoked,
        [
            ("calendar".to_owned(), "b1".to_owned()),
            ("notes".to_owned(), "b1".to_owned())
        ]
    );
}

#[tokio::test]
async fn spec_plugin_006_block_sweeps_past_a_failed_teardown() {
    let (_folder, apps, audit) = apps();
    let credentials = Receipts::holding(&["calendar", "notes"]);
    let apps = apps.with_credentials(credentials.clone());
    two_sourced_apps(&apps).await;
    *credentials.lose_answer_for.lock().unwrap() = Some("calendar".into());
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
            .await,
        Err(AppsError::CredentialsUnavailable)
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::SourceBlockFailed {
            source: "example.com".into(),
            before: false,
            blocked: true,
            stored: true,
            ended: vec!["notes".into()],
            failed: vec!["calendar".into()],
            reason: "credentials_unavailable",
        })
    );
    let listed: Vec<String> = apps
        .installed()
        .await
        .unwrap()
        .into_iter()
        .map(|app| app.app_id)
        .collect();
    assert_eq!(listed, ["calendar"]);
    *credentials.lose_answer_for.lock().unwrap() = None;
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
            .await,
        Ok(vec!["calendar".to_owned(), "notes".to_owned()]),
        "a retry answers every app the request ended"
    );
    let keys = credentials.keys_for("calendar");
    assert_eq!(keys.len(), 2);
    assert_eq!(
        keys[0], keys[1],
        "a retry of the block revokes under the same key"
    );
    assert!(apps.installed().await.unwrap().is_empty());
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::SourceBlockChanged {
            source: "example.com".into(),
            before: true,
            blocked: true,
            ended: vec!["calendar".into(), "notes".into()],
        })
    );
}

#[tokio::test]
async fn spec_plugin_006_block_lists_an_app_removed_before_its_record_failed() {
    let (_folder, apps, audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    *audit.refuse_once_at.lock().unwrap() = Some(events(&audit).len() + 2);
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
            .await,
        Err(AppsError::AuditUnavailable)
    );
    assert!(apps.installed().await.unwrap().is_empty());
    let recorded = events(&audit);
    assert_eq!(
        recorded[recorded.len() - 2..],
        [
            AppsEvent::UninstallRequested {
                package_version: "1.0.0".into()
            },
            AppsEvent::SourceBlockFailed {
                source: "example.com".into(),
                before: false,
                blocked: true,
                stored: true,
                ended: vec!["notes".into()],
                failed: vec!["notes".into()],
                reason: "audit_unavailable",
            },
        ]
    );
}

#[tokio::test]
async fn spec_plugin_006_no_app_installs_past_what_one_listing_frame_holds() {
    let (_folder, apps, audit) = apps();
    let long_source =
        ["a", "b", "c"].map(|label| label.repeat(63)).join(".") + "." + &"d".repeat(61);
    assert_eq!(long_source.len(), 253);
    let mut installed = 0;
    let refused = loop {
        let (package, digest) =
            from_source(&apps, &format!("{installed:0>64}"), "1.0.0", &long_source).await;
        let recorded = events(&audit).len();
        match apps
            .install(
                owner(),
                format!("r{installed}"),
                &package,
                &digest,
                SetupChoice::default(),
            )
            .await
        {
            Ok(_) => installed += 1,
            Err(error) => {
                assert_eq!(events(&audit).len(), recorded);
                break error;
            }
        }
    };
    assert_eq!(refused, AppsError::LimitReached);
    assert!(installed < nessa_installed_apps::application::MAX_INSTALLED_APPS);
    let listed = apps.installed().await.unwrap();
    assert_eq!(listed.len(), installed);
    assert!(listing_fits(&listed));
}

#[tokio::test]
async fn spec_plugin_006_registry_lists_source() {
    let (_folder, apps, _audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.2.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    let local = apps
        .starter("calendar".into(), "0.3.0".into(), None)
        .await
        .unwrap();
    install_from(&apps, &local.package, &local.review.digest).await;
    let listed: Vec<(String, String, String, Option<String>)> = apps
        .installed()
        .await
        .unwrap()
        .into_iter()
        .map(|app| (app.app_id, app.package_version, app.digest, app.source))
        .collect();
    assert_eq!(
        listed,
        vec![
            (
                "calendar".into(),
                "0.3.0".into(),
                local.review.digest.clone(),
                None
            ),
            (
                "notes".into(),
                "1.2.0".into(),
                digest.clone(),
                Some("apps.example.com".into())
            ),
        ]
    );
    let read = apps.read(id("notes")).await.unwrap();
    assert_eq!(read.review.source.as_deref(), Some("apps.example.com"));
    assert_eq!(read.review.digest, digest);
    let bad = sourced(&local.package, "Example.com");
    assert_eq!(apps.review(&bad).await, Err(AppsError::PackageInvalid));
}

fn shaped(
    package: &InlinePackage,
    version: &str,
    capabilities: &[&str],
    desktop: &[&str],
    source: Option<&str>,
) -> InlinePackage {
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&STANDARD.decode(&package.manifest_base64).unwrap()).unwrap();
    manifest["packageVersion"] = version.into();
    manifest["requestedCapabilities"] = capabilities.into();
    if !desktop.is_empty() {
        manifest["desktop"] = desktop.into();
    }
    if let Some(source) = source {
        manifest["source"] = source.into();
    }
    InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: package.assets.clone(),
    }
}

async fn version_of(
    apps: &InstalledApps,
    version: &str,
    capabilities: &[&str],
    desktop: &[&str],
    source: Option<&str>,
) -> (InlinePackage, String) {
    let starter = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    let package = shaped(&starter.package, version, capabilities, desktop, source);
    let digest = apps.review(&package).await.unwrap().digest;
    (package, digest)
}

async fn live_notes(
    apps: &InstalledApps,
    package: &InlinePackage,
    digest: &str,
    turned_off: Vec<nessa_types::app_rights::PluginRight>,
) {
    apps.install(
        owner(),
        "install-notes".into(),
        package,
        digest,
        SetupChoice {
            turned_off: Some(turned_off),
            sidebar: false,
        },
    )
    .await
    .unwrap();
    apps.set_up(&owner(), &Rooms::default(), &id("notes"))
        .await
        .unwrap();
}

async fn held_digest(apps: &InstalledApps) -> String {
    apps.read(id("notes")).await.unwrap().review.digest
}

fn approved_by_person(digest: &str) -> nessa_installed_apps::application::UpdateApproval {
    nessa_installed_apps::application::UpdateApproval {
        reviewed_digest: digest.to_owned(),
        turned_off: Some(vec![]),
    }
}

#[tokio::test]
async fn spec_appright_004_an_install_that_names_no_choice_leaves_what_reaches_everywhere_off() {
    use nessa_types::app_rights::PluginRight;
    for right in PluginRight::ALL {
        let name = right.as_str();
        let wide = name.ends_with(".everywhere") || name == "everything";
        for (turned_off, off) in [
            (None, wide),
            (Some(vec![]), false),
            (Some(vec![right]), true),
        ] {
            let (_folder, apps, audit) = apps();
            let (package, digest) =
                version_of(&apps, "1.0.0", &[name], &[], Some("apps.example.com")).await;
            let choice = SetupChoice {
                turned_off,
                sidebar: false,
            };
            let expected = if off { vec![name] } else { vec![] };
            for request in ["i1", "again"] {
                apps.install(owner(), request.into(), &package, &digest, choice.clone())
                    .await
                    .unwrap();
                let kept = apps.read_setup(&id("notes")).await.unwrap().turned_off;
                assert_eq!(kept, expected, "{name} {choice:?}");
            }
            assert!(events(&audit).contains(&AppsEvent::InstallRequested {
                digest,
                package_version: "1.0.0".into(),
                trust: "local",
                turned_off: expected,
                sidebar: false,
            }));
        }
    }
}

#[tokio::test]
async fn spec_appright_004_an_approved_update_that_names_no_choice_turns_nothing_wide_on() {
    use nessa_installed_apps::application::{UpdateApproval, UpdateOutcome};
    use nessa_types::app_rights::PluginRight::{self, *};
    type Case = (
        &'static [PluginRight],
        &'static [PluginRight],
        &'static [PluginRight],
        &'static [&'static str],
    );
    let cases: [Case; 8] = [
        (
            &[SessionsChangeEverywhere],
            &[],
            &[SessionsReadEverywhere, SessionsChangeEverywhere],
            &[],
        ),
        (
            &[SessionsChangeEverywhere],
            &[SessionsChangeEverywhere],
            &[SessionsReadEverywhere, SessionsChangeEverywhere],
            &["sessions.change.everywhere", "sessions.read.everywhere"],
        ),
        (
            &[SessionsChangeEverywhere],
            &[],
            &[SessionsReadEverywhere],
            &["sessions.read.everywhere"],
        ),
        (
            &[SessionsRead],
            &[],
            &[SessionsRead, IssuesRead, TerminalsChangeEverywhere],
            &["terminals.change.everywhere"],
        ),
        (
            &[SessionsRead, SessionsChange],
            &[SessionsChange],
            &[SessionsRead, SessionsChange, SessionsReadEverywhere],
            &["sessions.change", "sessions.read.everywhere"],
        ),
        (
            &[SessionsReadEverywhere],
            &[],
            &[SessionsReadEverywhere, SessionsChangeEverywhere],
            &["sessions.change.everywhere"],
        ),
        (
            &[Everything],
            &[],
            &[Everything, SessionsReadEverywhere],
            &[],
        ),
        (
            &[Everything],
            &[Everything],
            &[Everything, SessionsReadEverywhere],
            &["everything", "sessions.read.everywhere"],
        ),
    ];
    for (first, off, next, expected) in cases {
        let (_folder, apps, _audit) = apps_with_credentials();
        let named = |rights: &[PluginRight]| -> Vec<&str> {
            rights.iter().map(|right| right.as_str()).collect()
        };
        let (package, digest) = version_of(&apps, "1.0.0", &named(first), &[], None).await;
        live_notes(&apps, &package, &digest, off.to_vec()).await;
        let (package, digest) = version_of(&apps, "1.1.0", &named(next), &[], None).await;
        let asked = apps
            .update(
                owner(),
                Some(&Chats::default()),
                "u0".into(),
                &package,
                None,
            )
            .await
            .unwrap();
        let UpdateOutcome::Asked { turned_off, .. } = asked else {
            panic!("{asked:?}");
        };
        let mut off_unless_said = named(&turned_off);
        off_unless_said.sort_unstable();
        assert_eq!(off_unless_said, expected, "{first:?} {off:?} {next:?}");
        let updated = apps
            .update(
                owner(),
                Some(&Chats::default()),
                "u1".into(),
                &package,
                Some(UpdateApproval {
                    reviewed_digest: digest,
                    turned_off: None,
                }),
            )
            .await
            .unwrap();
        let UpdateOutcome::Updated { setup, .. } = updated else {
            panic!("{updated:?}");
        };
        assert_eq!(setup.turned_off, expected, "{first:?} {off:?} {next:?}");
    }
}

#[tokio::test]
async fn spec_plugin_005_trust_tags() {
    use nessa_apps_core::update::VersionTrust;
    use nessa_installed_apps::application::UpdateOutcome;
    let (_folder, apps, _audit) = apps();
    let (first, first_digest) =
        version_of(&apps, "1.0.0", &[], &[], Some("apps.example.com")).await;
    let (team, team_digest) = version_of(&apps, "1.1.0", &[], &[], Some("apps.example.com")).await;
    let (blocked, _) = version_of(&apps, "1.2.0", &[], &[], Some("apps.blocked.com")).await;
    approve(&apps, "a1".into(), &team).await.unwrap();
    apps.block_source(owner(), None, "b1".into(), source("blocked.com"), true)
        .await
        .unwrap();
    assert_eq!(
        apps.review(&first).await.unwrap().trust,
        VersionTrust::Local
    );
    assert_eq!(
        apps.review(&team).await.unwrap().trust,
        VersionTrust::ApprovedByTeam
    );
    assert_eq!(
        apps.review(&blocked).await.unwrap().trust,
        VersionTrust::Blocked
    );
    apps.install(
        owner(),
        "install-notes".into(),
        &first,
        &first_digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    assert_eq!(
        apps.read_setup(&id("notes")).await.unwrap().trust,
        VersionTrust::Local
    );
    match apps.update(owner(), None, "u1".into(), &team, None).await {
        Ok(UpdateOutcome::Asked { review, .. }) => {
            assert_eq!(review.trust, VersionTrust::ApprovedByTeam);
            assert_eq!(review.digest, team_digest);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn spec_plugin_005_blocked_cannot_set_up() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (first, first_digest) = version_of(&apps, "1.0.0", &[], &[], Some("apps.good.com")).await;
    let (moved, moved_digest) = version_of(&apps, "1.1.0", &[], &[], Some("apps.bad.com")).await;
    live_notes(&apps, &first, &first_digest, vec![]).await;
    apps.block_source(owner(), None, "b1".into(), source("bad.com"), true)
        .await
        .unwrap();
    let recorded = events(&audit).len();
    assert_eq!(
        apps.update(owner(), None, "u1".into(), &moved, None).await,
        Err(AppsError::Blocked)
    );
    assert_eq!(
        apps.update(
            owner(),
            None,
            "u2".into(),
            &moved,
            Some(approved_by_person(&moved_digest))
        )
        .await,
        Err(AppsError::Blocked),
        "the person's approval does not reach past a block"
    );
    assert_eq!(events(&audit).len(), recorded, "nothing is recorded");
    assert_eq!(held_digest(&apps).await, first_digest);
}

#[tokio::test]
async fn spec_plugin_005_local_update_asks_again() {
    use nessa_apps_core::update::VersionTrust;
    use nessa_installed_apps::application::{UpdateApprover, UpdateOutcome};
    use nessa_types::app_rights::PluginRight;
    let (_folder, apps, audit) = apps_with_credentials();
    let (first, first_digest) = version_of(
        &apps,
        "1.0.0",
        &["sessions.read", "sessions.change"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let (next, next_digest) = version_of(
        &apps,
        "1.1.0",
        &["sessions.read", "sessions.change"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    live_notes(
        &apps,
        &first,
        &first_digest,
        vec![PluginRight::SessionsChange],
    )
    .await;
    let before = apps.read_setup(&id("notes")).await.unwrap();
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);

    let asked = apps
        .update(owner(), Some(&chats), "u1".into(), &next, None)
        .await
        .unwrap();
    let UpdateOutcome::Asked {
        review, turned_off, ..
    } = asked
    else {
        panic!("{asked:?}");
    };
    assert_eq!(
        (review.digest.as_str(), review.trust, turned_off),
        (
            next_digest.as_str(),
            VersionTrust::Local,
            vec![PluginRight::SessionsChange]
        )
    );
    assert_eq!(held_digest(&apps).await, first_digest, "nothing installed");
    assert_eq!(apps.read_setup(&id("notes")).await.unwrap(), before);
    assert!(chats.asked.lock().unwrap().is_empty(), "nothing ended");
    let asked_record = audit.records.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        (
            asked_record.app_id.as_str(),
            asked_record.request_id.as_str(),
            asked_record.caller,
            asked_record.cause,
            asked_record.event
        ),
        (
            "notes",
            "u1",
            owner(),
            AppsCause::CallerRequested,
            AppsEvent::UpdateAsked {
                from_digest: first_digest.clone(),
                digest: next_digest.clone(),
                package_version: "1.1.0".into(),
                trust: "local",
                installed_trust: "local",
                widened: false,
            }
        )
    );

    approve(&apps, "a1".into(), &next).await.unwrap();
    assert!(
        matches!(
            apps.update(owner(), Some(&chats), "u2".into(), &next, None)
                .await,
            Ok(UpdateOutcome::Asked { .. })
        ),
        "a local app's version asks again even once the team approves it"
    );
    assert_eq!(
        apps.update(
            owner(),
            Some(&chats),
            "u3".into(),
            &next,
            Some(approved_by_person(&first_digest))
        )
        .await,
        Err(AppsError::ReviewStale)
    );

    let recorded = events(&audit).len();
    let updated = apps
        .update(
            owner(),
            Some(&chats),
            "u4".into(),
            &next,
            Some(nessa_installed_apps::application::UpdateApproval {
                reviewed_digest: next_digest.clone(),
                turned_off: Some(vec![PluginRight::SessionsRead]),
            }),
        )
        .await
        .unwrap();
    let UpdateOutcome::Updated { app, setup, .. } = updated else {
        panic!("{updated:?}");
    };
    assert_eq!(
        (app.digest.as_str(), app.package_version.as_str()),
        (next_digest.as_str(), "1.1.0")
    );
    assert_eq!(setup.install_id, before.install_id);
    assert_eq!(setup.project_id, before.project_id);
    assert_eq!(setup.step, before.step);
    assert_eq!(setup.generation.get(), before.generation.get() + 1);
    assert_eq!(setup.turned_off, ["sessions.change", "sessions.read"]);
    assert_eq!(
        setup.trust,
        VersionTrust::Local,
        "an app keeps the trust it was installed under"
    );
    assert_eq!(held_digest(&apps).await, next_digest);
    assert!(chats.is_fenced("app:owner:notes"));
    assert_eq!(chats.of("app:owner:notes"), vec![("n1".into(), false)]);
    assert_eq!(
        events(&audit)[recorded..].to_vec(),
        vec![
            AppsEvent::UpdateRequested {
                from_digest: first_digest.clone(),
                digest: next_digest.clone(),
                package_version: "1.1.0".into(),
                trust: "team",
                installed_trust: "local",
                widened: false,
                approved_by: UpdateApprover::Person,
                turned_off: vec!["sessions.read", "sessions.change"],
            },
            AppsEvent::CredentialsRevoked { revoked: 1 },
            AppsEvent::ConversationsStopped,
            AppsEvent::Updated {
                from_digest: first_digest.clone(),
                digest: next_digest.clone(),
                generation: setup.generation.get(),
            },
        ]
    );
    let records = audit.records.lock().unwrap()[recorded..].to_vec();
    assert_eq!(records[0].operation_id, records[3].operation_id);
    assert!(records.iter().all(|record| record.request_id == "u4"));

    assert!(
        matches!(
            apps.update(owner(), Some(&chats), "u4".into(), &next, None)
                .await,
            Ok(UpdateOutcome::Updated { .. })
        ),
        "a retry of the installed version answers it as installed"
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::Updated {
            from_digest: next_digest.clone(),
            digest: next_digest.clone(),
            generation: setup.generation.get(),
        })
    );
}

#[tokio::test]
async fn spec_plugin_005_wider_update_asks_again() {
    use nessa_installed_apps::application::{UpdateApprover, UpdateOutcome};
    use nessa_types::app_rights::PluginRight;
    let (_folder, apps, audit) = apps_with_credentials();
    let (first, first_digest) = version_of(
        &apps,
        "1.0.0",
        &["sessions.read", "sessions.change"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let (same, same_digest) = version_of(
        &apps,
        "1.1.0",
        &["sessions.change", "sessions.read"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let (narrower, narrower_digest) = version_of(
        &apps,
        "1.2.0",
        &["sessions.change"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let (github, github_digest) = version_of(
        &apps,
        "1.3.0",
        &["sessions.change", "issues.read.everywhere"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let (notifying, notifying_digest) = version_of(
        &apps,
        "1.4.0",
        &["sessions.change"],
        &["notifications"],
        Some("apps.example.com"),
    )
    .await;
    for (package, digest) in [
        (&first, &first_digest),
        (&same, &same_digest),
        (&narrower, &narrower_digest),
        (&github, &github_digest),
        (&notifying, &notifying_digest),
    ] {
        approve(&apps, format!("a-{digest}"), package)
            .await
            .unwrap();
    }
    live_notes(
        &apps,
        &first,
        &first_digest,
        vec![PluginRight::SessionsChange],
    )
    .await;

    let on_check = apps
        .update(owner(), None, "u1".into(), &same, None)
        .await
        .unwrap();
    let UpdateOutcome::Updated { setup, .. } = on_check else {
        panic!("{on_check:?}");
    };
    assert_eq!(
        setup.turned_off,
        vec!["sessions.change".to_owned()],
        "what was off stays off"
    );
    assert!(events(&audit).contains(&AppsEvent::UpdateRequested {
        from_digest: first_digest.clone(),
        digest: same_digest.clone(),
        package_version: "1.1.0".into(),
        trust: "team",
        installed_trust: "team",
        widened: false,
        approved_by: UpdateApprover::SignatureCheck,
        turned_off: vec!["sessions.change"],
    }));
    assert!(matches!(
        apps.update(owner(), None, "u2".into(), &narrower, None)
            .await,
        Ok(UpdateOutcome::Updated { .. })
    ));
    assert_eq!(held_digest(&apps).await, narrower_digest);

    for (wider, digest, version) in [
        (&github, &github_digest, "1.3.0"),
        (&notifying, &notifying_digest, "1.4.0"),
    ] {
        let asked = apps
            .update(owner(), None, format!("w-{version}"), wider, None)
            .await
            .unwrap();
        assert!(matches!(asked, UpdateOutcome::Asked { .. }), "{version}");
        assert_eq!(
            events(&audit).last(),
            Some(&AppsEvent::UpdateAsked {
                from_digest: narrower_digest.clone(),
                digest: digest.clone(),
                package_version: version.into(),
                trust: "team",
                installed_trust: "team",
                widened: true,
            })
        );
        assert_eq!(held_digest(&apps).await, narrower_digest);
    }
}

#[tokio::test]
async fn spec_plugin_005_an_update_that_cannot_end_the_app_or_be_recorded_installs_nothing() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (first, first_digest) = version_of(&apps, "1.0.0", &["sessions.read"], &[], None).await;
    let (next, next_digest) = version_of(&apps, "1.1.0", &["sessions.read"], &[], None).await;
    live_notes(&apps, &first, &first_digest, vec![]).await;
    let before = apps.read_setup(&id("notes")).await.unwrap();
    let chats = Chats::default();
    *chats.fails.lock().unwrap() = true;
    assert_eq!(
        apps.update(
            owner(),
            Some(&chats),
            "u1".into(),
            &next,
            Some(approved_by_person(&next_digest))
        )
        .await,
        Err(AppsError::ConversationsUnavailable)
    );
    assert_eq!(
        events(&audit).last(),
        Some(&AppsEvent::UpdateFailed {
            from_digest: first_digest.clone(),
            digest: next_digest.clone(),
            reason: "conversations_unavailable",
        })
    );
    assert_eq!(held_digest(&apps).await, first_digest);
    assert_eq!(apps.read_setup(&id("notes")).await.unwrap(), before);

    *chats.fails.lock().unwrap() = false;
    let asked = chats.asked.lock().unwrap().len();
    let recorded = audit.records.lock().unwrap().len();
    *audit.refuse_from.lock().unwrap() = Some(recorded);
    assert_eq!(
        apps.update(
            owner(),
            Some(&chats),
            "u2".into(),
            &next,
            Some(approved_by_person(&next_digest))
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    assert_eq!(held_digest(&apps).await, first_digest);
    assert_eq!(apps.read_setup(&id("notes")).await.unwrap(), before);
    assert_eq!(chats.asked.lock().unwrap().len(), asked);
}

#[tokio::test]
async fn spec_plugin_005_an_app_not_set_up_is_not_updated() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (first, first_digest) = version_of(&apps, "1.0.0", &["sessions.read"], &[], None).await;
    let (next, next_digest) = version_of(&apps, "1.1.0", &["sessions.read"], &[], None).await;
    assert_eq!(
        apps.update(owner(), None, "u0".into(), &next, None).await,
        Err(AppsError::NotInstalled)
    );
    install_from(&apps, &first, &first_digest).await;
    let recorded = events(&audit).len();
    assert_eq!(
        apps.update(
            owner(),
            Some(&Chats::default()),
            "u1".into(),
            &next,
            Some(approved_by_person(&next_digest))
        )
        .await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(events(&audit).len(), recorded);
    assert_eq!(held_digest(&apps).await, first_digest);
}

fn fits_below_two(listed: &[nessa_installed_apps::application::Installed]) -> bool {
    listed
        .iter()
        .all(|app| app.package_version.as_str() < "2.0.0")
}

#[tokio::test]
async fn spec_plugin_005_an_update_the_list_cannot_hold_installs_nothing() {
    let (_folder, apps, audit) = apps_fitting(fits_below_two);
    let apps = apps.with_credentials(Arc::new(Principals));
    let (first, first_digest) = version_of(&apps, "1.0.0", &["sessions.read"], &[], None).await;
    let (next, next_digest) = version_of(&apps, "2.0.0", &["sessions.read"], &[], None).await;
    live_notes(&apps, &first, &first_digest, vec![]).await;
    let recorded = events(&audit).len();
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    assert_eq!(
        apps.update(
            owner(),
            Some(&chats),
            "u1".into(),
            &next,
            Some(approved_by_person(&next_digest))
        )
        .await,
        Err(AppsError::LimitReached)
    );
    assert_eq!(events(&audit).len(), recorded, "nothing was recorded");
    assert!(chats.asked.lock().unwrap().is_empty(), "nothing ended");
    assert_eq!(held_digest(&apps).await, first_digest);
}

async fn add(
    apps: &InstalledApps,
    request_id: &str,
    app: &str,
    digest: &str,
    choice: SetupChoice,
) -> Result<nessa_installed_apps::application::Installed, AppsError> {
    let read = apps
        .catalogue_read(id(app), digest.to_owned())
        .await
        .unwrap();
    apps.install(
        owner(),
        request_id.into(),
        &read.package,
        &read.review.digest,
        choice,
    )
    .await
}

fn install_trust(audit: &Kept) -> Option<&'static str> {
    events(audit).into_iter().find_map(|event| match event {
        AppsEvent::InstallRequested { trust, .. } => Some(trust),
        _ => None,
    })
}

#[tokio::test]
async fn spec_plugin_018_add_installs_under_the_trust_the_sheet_showed() {
    use nessa_apps_core::shipped::SHIPPED;
    use nessa_apps_core::update::VersionTrust;
    let (_folder, apps, audit) = apps();
    let shipped = SHIPPED[0];
    let read = apps
        .catalogue_read(id(shipped.app), shipped.digest.to_owned())
        .await
        .unwrap();
    assert_eq!(read.review.trust, VersionTrust::MadeByNessa);
    add(
        &apps,
        "i1",
        shipped.app,
        shipped.digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    assert_eq!(install_trust(&audit), Some("nessa"));
    assert!(apps
        .catalogue()
        .await
        .unwrap()
        .iter()
        .all(|entry| entry.app_id != shipped.app));
    assert_eq!(
        apps.catalogue_read(id(shipped.app), shipped.digest.to_owned())
            .await
            .err(),
        Some(AppsError::NotInstalled)
    );
}

#[tokio::test]
async fn spec_plugin_020_an_app_nessa_made_is_offered_the_shipped_version_and_updates_in_place() {
    use nessa_apps_core::shipped::SHIPPED;
    use nessa_apps_core::update::VersionTrust;
    use nessa_installed_apps::application::{UpdateApproval, UpdateOutcome};
    use nessa_types::app_rights::PluginRight;
    let (_folder, apps, _audit) = apps_with_credentials();
    let shipped = SHIPPED[1];
    let offered = || async {
        apps.catalogue()
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| entry.app_id == shipped.app)
            .map(|entry| (entry.digest, entry.trust, entry.replaces))
            .collect::<Vec<_>>()
    };
    let bundled = apps
        .catalogue_read(id(shipped.app), shipped.digest.to_owned())
        .await
        .unwrap();
    add(
        &apps,
        "i1",
        shipped.app,
        shipped.digest,
        SetupChoice {
            turned_off: Some(vec![PluginRight::SessionsChange]),
            sidebar: true,
        },
    )
    .await
    .unwrap();
    apps.set_up(&owner(), &Rooms::default(), &id(shipped.app))
        .await
        .unwrap();
    assert_eq!(offered().await, vec![], "the shipped version is installed");

    let other = sourced(&bundled.package, "apps.example.com");
    let other_digest = apps.review(&other).await.unwrap().digest;
    let chats = Chats::default();
    let moved = apps
        .update(
            owner(),
            Some(&chats),
            "u1".into(),
            &other,
            Some(UpdateApproval {
                reviewed_digest: other_digest.clone(),
                turned_off: Some(vec![PluginRight::SessionsChange]),
            }),
        )
        .await
        .unwrap();
    assert!(matches!(moved, UpdateOutcome::Updated { .. }), "{moved:?}");
    let before = apps.read_setup(&id(shipped.app)).await.unwrap();
    assert_eq!(before.trust, VersionTrust::MadeByNessa);
    assert_eq!(
        offered().await,
        vec![(
            shipped.digest.to_owned(),
            VersionTrust::MadeByNessa,
            Some(other_digest.clone())
        )]
    );

    let read = apps
        .catalogue_read(id(shipped.app), shipped.digest.to_owned())
        .await
        .unwrap();
    let updated = apps
        .update(owner(), Some(&chats), "u2".into(), &read.package, None)
        .await
        .unwrap();
    let UpdateOutcome::Updated { app, setup, .. } = updated else {
        panic!("{updated:?}");
    };
    assert_eq!(app.digest, shipped.digest);
    assert!(app.mounted_sidebar);
    assert_eq!(
        (
            setup.install_id,
            setup.project_id,
            setup.trust,
            setup.turned_off
        ),
        (
            before.install_id,
            before.project_id,
            before.trust,
            vec!["sessions.change".to_owned()]
        )
    );
    assert_eq!(offered().await, vec![]);

    apps.update(
        owner(),
        Some(&chats),
        "u3".into(),
        &other,
        Some(UpdateApproval {
            reviewed_digest: other_digest,
            turned_off: Some(vec![PluginRight::SessionsChange]),
        }),
    )
    .await
    .unwrap();
    assert_eq!(offered().await.len(), 1);
    *chats.fails.lock().unwrap() = true;
    apps.uninstall(owner(), Some(&chats), "x1".into(), id(shipped.app))
        .await
        .unwrap_err();
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    assert_eq!(offered().await, vec![], "an app being removed");
}

#[tokio::test]
async fn spec_plugin_018_an_approval_withdrawn_before_add_installs_as_local() {
    let (_folder, apps, audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    approve(&apps, "a1".into(), &package).await.unwrap();
    let read = apps
        .catalogue_read(id("notes"), digest.clone())
        .await
        .unwrap();
    assert_eq!(
        read.review.trust,
        nessa_apps_core::update::VersionTrust::ApprovedByTeam
    );
    withdraw(&apps, "a2".into(), &digest).await.unwrap();
    apps.install(
        owner(),
        "i1".into(),
        &read.package,
        &digest,
        SetupChoice::default(),
    )
    .await
    .unwrap();
    assert_eq!(install_trust(&audit), Some("local"));
}

#[tokio::test]
async fn spec_plugin_018_a_source_blocked_before_add_installs_nothing() {
    let (_folder, apps, audit) = apps();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    approve(&apps, "a1".into(), &package).await.unwrap();
    let read = apps
        .catalogue_read(id("notes"), digest.clone())
        .await
        .unwrap();
    apps.block_source(owner(), None, "b1".into(), source("example.com"), true)
        .await
        .unwrap();
    let recorded = events(&audit).len();
    assert_eq!(
        apps.install(
            owner(),
            "i1".into(),
            &read.package,
            &digest,
            SetupChoice::default(),
        )
        .await,
        Err(AppsError::Blocked)
    );
    assert_eq!(events(&audit).len(), recorded);
    assert!(apps.installed().await.unwrap().is_empty());
    assert!(apps
        .catalogue()
        .await
        .unwrap()
        .iter()
        .all(|entry| entry.app_id != "notes"));
}

#[tokio::test]
async fn spec_plugin_018_an_app_another_window_added_is_not_added_again() {
    let (_folder, apps, _audit) = apps();
    let (package, digest) = version_of(
        &apps,
        "1.0.0",
        &["sessions.read"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    approve(&apps, "a1".into(), &package).await.unwrap();
    let read = apps
        .catalogue_read(id("notes"), digest.clone())
        .await
        .unwrap();
    add(&apps, "i1", "notes", &digest, SetupChoice::default())
        .await
        .unwrap();
    assert_eq!(
        apps.install(
            owner(),
            "i2".into(),
            &read.package,
            &digest,
            SetupChoice {
                turned_off: Some(vec![nessa_types::app_rights::PluginRight::SessionsRead]),
                sidebar: false,
            },
        )
        .await,
        Err(AppsError::AlreadyInstalled)
    );
}

#[tokio::test]
async fn spec_plugin_018_approvals_leave_room_for_every_version_nessa_may_ship() {
    use nessa_apps_core::shipped::MAX_SHIPPED_VERSIONS;
    let (_folder, tight, _) = apps_with(listing_fits, |entries| {
        entries.len() <= MAX_SHIPPED_VERSIONS
    });
    let (package, _) = version_of(&tight, "1.0.0", &[], &[], Some("apps.example.com")).await;
    assert_eq!(
        approve(&tight, "a1".into(), &package).await,
        Err(AppsError::TeamRulesFull)
    );
    let (_folder, roomy, _) = apps_with(listing_fits, |entries| {
        entries.len() <= MAX_SHIPPED_VERSIONS + 1
    });
    assert_eq!(approve(&roomy, "a1".into(), &package).await, Ok(true));
}

fn older_store(folder: &std::path::Path, digest: &str) -> std::path::PathBuf {
    let root = folder.join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("apps.sqlite3");
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!(
            "../../nessa-app-package/tests/fixtures/installed_store_v4.sql"
        ))
        .unwrap();
    connection
        .execute(
            "INSERT INTO team_approved_versions (app_id, digest) VALUES ('notes', ?1)",
            [digest],
        )
        .unwrap();
    drop(connection);
    path
}

#[tokio::test]
async fn spec_plugin_018_approvals_an_older_store_held_are_recorded_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let path = older_store(folder.path(), &"a".repeat(64));
    let audit = Arc::new(Kept::default());
    *audit.refuse_from.lock().unwrap() = Some(0);
    let open = || {
        InstalledApps::new(
            Box::new(SqliteAppStore::open(&path).unwrap()),
            audit.clone(),
            versions(),
            listing_fits,
            catalogue_fits,
        )
    };
    assert_eq!(open().settle_unrecorded(), Err(AppsError::AuditUnavailable));
    *audit.refuse_from.lock().unwrap() = None;
    let apps = open();
    assert_eq!(apps.settle_unrecorded(), Ok(1));
    assert_eq!(apps.settle_unrecorded(), Ok(0));
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        (
            records[0].app_id.as_str(),
            &records[0].cause,
            &records[0].event
        ),
        (
            "notes",
            &AppsCause::StoreUpgraded,
            &AppsEvent::ApprovalDropped {
                digest: "a".repeat(64)
            }
        )
    );
    assert!(apps
        .catalogue()
        .await
        .unwrap()
        .iter()
        .all(|entry| entry.app_id != "notes"));
}

#[tokio::test]
async fn spec_plugin_018_approving_a_dropped_version_again_records_the_drop_first() {
    let (_starting, starter, _) = apps();
    let (package, digest) = version_of(&starter, "1.0.0", &[], &[], Some("apps.example.com")).await;
    let folder = tempfile::tempdir().unwrap();
    let path = older_store(folder.path(), &digest);
    let audit = Arc::new(Kept::default());
    let apps = InstalledApps::new(
        Box::new(SqliteAppStore::open(&path).unwrap()),
        audit.clone(),
        versions(),
        listing_fits,
        catalogue_fits,
    );
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(
        approve(&apps, "a0".into(), &package).await,
        Err(AppsError::AuditUnavailable)
    );
    *audit.refuse_from.lock().unwrap() = None;
    assert_eq!(approve(&apps, "a1".into(), &package).await, Ok(true));
    assert_eq!(
        apps.settle_unrecorded(),
        Ok(0),
        "nothing says dropped after the version is approved again"
    );
    let approval = |before, approved| AppsEvent::ApprovalChanged {
        digest: digest.clone(),
        before,
        approved,
    };
    assert_eq!(
        events(&audit),
        vec![
            AppsEvent::ApprovalDropped {
                digest: digest.clone()
            },
            AppsEvent::ApprovalChangeRequested {
                digest: digest.clone(),
                before: false,
                approved: true,
            },
            approval(false, true),
        ]
    );
}

#[tokio::test]
async fn spec_plugin_018_a_drop_recorded_twice_is_one_record() {
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("audit");
    for store in ["first", "again"] {
        let held = folder.path().join(store);
        nessa_local_storage::create_directory(&held).unwrap();
        let path = older_store(&held, &"a".repeat(64));
        let apps = InstalledApps::new(
            Box::new(SqliteAppStore::open(&path).unwrap()),
            Arc::new(nessa_gateway_work::installed_apps::DurableAppsAudit::new(
                directory.clone(),
                Arc::new(Noon),
            )),
            versions(),
            listing_fits,
            catalogue_fits,
        );
        assert_eq!(apps.settle_unrecorded(), Ok(1));
    }
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
}

struct Noon;

impl nessa_auth_ports::application::ports::Clock for Noon {
    fn unix_milliseconds(&self) -> u64 {
        43_200_000
    }
}

#[test]
fn spec_plugin_018_a_dropped_approval_is_recorded_as_the_systems() {
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("audit");
    let audit = nessa_gateway_work::installed_apps::DurableAppsAudit::new(
        directory.clone(),
        Arc::new(Noon),
    );
    audit
        .record(&AppsRecord {
            operation_id: "op".into(),
            request_id: "store-upgrade".into(),
            app_id: "notes".into(),
            caller: owner(),
            cause: AppsCause::StoreUpgraded,
            event: AppsEvent::ApprovalDropped {
                digest: "a".repeat(64),
            },
        })
        .unwrap();
    let kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("app-op-dropped.json")).unwrap())
            .unwrap();
    assert_eq!(kept["kind"], "app_team_approval");
    assert_eq!(kept["cause"], "store_upgraded");
    assert_eq!(kept["initiator"], serde_json::json!({ "kind": "system" }));
    assert_eq!(
        kept["details"],
        serde_json::json!({ "digest": "a".repeat(64), "before": true, "after": false })
    );
}

fn reopened(folder: &tempfile::TempDir, audit: &Arc<Kept>) -> InstalledApps {
    InstalledApps::new(
        Box::new(
            SqliteAppStore::open(&folder.path().join("private").join("apps.sqlite3")).unwrap(),
        ),
        audit.clone(),
        versions(),
        listing_fits,
        catalogue_fits,
    )
    .with_credentials(Arc::new(Principals))
}

async fn rule(
    apps: &InstalledApps,
    request_id: &str,
    blocked: bool,
) -> Result<Vec<String>, AppsError> {
    apps.block_source(
        owner(),
        None,
        request_id.into(),
        source("example.com"),
        blocked,
    )
    .await
}

#[tokio::test]
async fn spec_plugin_006_half_removed_stays_refused() {
    let (folder, apps, audit) = apps_with_credentials();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    let (next, next_digest) = from_source(&apps, "notes", "1.1.0", "apps.example.com").await;
    live_notes(&apps, &package, &digest, vec![]).await;
    let chats = Chats::default();
    *audit.refuse_once_at.lock().unwrap() = Some(events(&audit).len() + 4);
    assert_eq!(
        apps.block_source(
            owner(),
            Some(&chats),
            "b1".into(),
            source("example.com"),
            true
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    assert_eq!(chats.removed.lock().unwrap().len(), 1, "the project went");
    assert_eq!(apps.installed().await.unwrap().len(), 1, "the row did not");
    assert_eq!(apps.admits(&id("notes")).await, Err(AppsError::Blocked));
    assert_eq!(rule(&apps, "b2", false).await, Ok(vec![]));

    let apps = reopened(&folder, &audit);
    assert_eq!(
        apps.admits(&id("notes")).await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(
        apps.set_up(&owner(), &Rooms::default(), &id("notes")).await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(
        apps.update(
            owner(),
            None,
            "u1".into(),
            &next,
            Some(approved_by_person(&next_digest))
        )
        .await,
        Err(AppsError::NotInstalled)
    );
    assert_eq!(
        apps.install(
            owner(),
            "i2".into(),
            &package,
            &digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AlreadyInstalled),
        "installing again does not bring a half-removed app back"
    );
    apps.uninstall(owner(), Some(&chats), "u2".into(), id("notes"))
        .await
        .unwrap();
    install_from(&apps, &package, &digest).await;
    assert_eq!(apps.admits(&id("notes")).await, Ok(()));
}

#[tokio::test]
async fn spec_plugin_006_a_teardown_that_erased_nothing_leaves_the_app_whole() {
    let (_folder, apps, _audit) = apps();
    let credentials = Receipts::holding(&["notes"]);
    let apps = apps.with_credentials(credentials.clone());
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    *credentials.lose_answer_for.lock().unwrap() = Some("notes".into());
    assert_eq!(
        rule(&apps, "b1", true).await,
        Err(AppsError::CredentialsUnavailable)
    );
    assert_eq!(rule(&apps, "b2", false).await, Ok(vec![]));
    assert_eq!(apps.admits(&id("notes")).await, Ok(()));
}

#[tokio::test]
async fn spec_plugin_006_a_block_replaced_and_asked_again_is_not_resumed_by_its_first_request() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    let cut_short = |request: &'static str| {
        *audit.refuse_once_at.lock().unwrap() = Some(events(&audit).len() + 2);
        rule(&apps, request, true)
    };
    assert_eq!(cut_short("a").await, Err(AppsError::AuditUnavailable));
    assert_eq!(rule(&apps, "b", false).await, Ok(vec![]));
    assert_eq!(cut_short("c").await, Err(AppsError::AuditUnavailable));
    let recorded = events(&audit).len();
    assert_eq!(
        rule(&apps, "a", true).await,
        Err(AppsError::RequestConflict)
    );
    assert_eq!(events(&audit).len(), recorded, "nothing is recorded");
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    assert_eq!(rule(&apps, "c", true).await, Ok(vec!["notes".to_owned()]));
    assert_eq!(
        rule(&apps, "a", true).await,
        Err(AppsError::RequestConflict)
    );
}

#[tokio::test]
async fn spec_plugin_006_retried_block_answered() {
    let (_folder, apps, audit) = apps_with_credentials();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    assert_eq!(rule(&apps, "b1", true).await, Ok(vec!["notes".to_owned()]));
    assert_eq!(rule(&apps, "b2", false).await, Ok(vec![]));
    install_from(&apps, &package, &digest).await;
    let recorded = events(&audit).len();
    assert_eq!(
        rule(&apps, "b1", true).await,
        Ok(vec!["notes".to_owned()]),
        "a finished request is answered as it was"
    );
    assert_eq!(
        apps.block_source(owner(), None, "b1".into(), source("example.org"), true)
            .await,
        Err(AppsError::RequestConflict)
    );
    assert_eq!(
        rule(&apps, "b2", true).await,
        Err(AppsError::RequestConflict)
    );
    assert_eq!(events(&audit).len(), recorded, "nothing is recorded");
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    assert_eq!(apps.admits(&id("notes")).await, Ok(()));

    *audit.refuse_once_at.lock().unwrap() = Some(recorded + 2);
    assert_eq!(
        rule(&apps, "b3", true).await,
        Err(AppsError::AuditUnavailable)
    );
    assert_eq!(rule(&apps, "b4", false).await, Ok(vec![]));
    apps.uninstall(owner(), None, "u1".into(), id("notes"))
        .await
        .unwrap();
    install_from(&apps, &package, &digest).await;
    let recorded = events(&audit).len();
    assert_eq!(
        rule(&apps, "b3", true).await,
        Err(AppsError::RequestConflict),
        "an unfinished block another rule replaced is never applied"
    );
    assert_eq!(events(&audit).len(), recorded);
    assert_eq!(apps.admits(&id("notes")).await, Ok(()));
    let another = AppsCaller {
        principal_id: "another".into(),
        ..owner()
    };
    assert_eq!(
        apps.block_source(another, None, "b1".into(), source("example.org"), true)
            .await,
        Ok(vec![]),
        "a request id is one admin's"
    );
}

async fn removed_unrecorded(blocked: bool) -> (tempfile::TempDir, Arc<Kept>, InlinePackage) {
    let (folder, apps, audit) = apps_with_credentials();
    let (package, digest) = from_source(&apps, "notes", "1.0.0", "apps.example.com").await;
    install_from(&apps, &package, &digest).await;
    let kept = events(&audit).len();
    let refused = if blocked {
        *audit.refuse_from.lock().unwrap() = Some(kept + 3);
        rule(&apps, "b1", true).await.err()
    } else {
        *audit.refuse_from.lock().unwrap() = Some(kept + 2);
        apps.uninstall(owner(), None, "u1".into(), id("notes"))
            .await
            .err()
    };
    assert_eq!(refused, Some(AppsError::AuditUnavailable));
    assert!(apps.installed().await.unwrap().is_empty(), "the row went");
    assert!(matches!(
        events(&audit).last(),
        Some(AppsEvent::UninstallRequested { .. })
    ));
    *audit.refuse_from.lock().unwrap() = None;
    (folder, audit, package)
}

fn removals(audit: &Kept) -> Vec<(String, AppsCaller, AppsCause)> {
    audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| record.event == AppsEvent::Uninstalled)
        .map(|record| {
            assert_eq!(record.app_id, "notes");
            (
                record.request_id.clone(),
                record.caller.clone(),
                record.cause.clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn spec_plugin_006_removal_outcome_kept() {
    let by_the_block = (
        "b1".to_owned(),
        owner(),
        AppsCause::SourceBlocked {
            source: source("example.com"),
        },
    );
    let (folder, audit, _) = removed_unrecorded(true).await;
    let apps = reopened(&folder, &audit);
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(apps.settle_unrecorded(), Err(AppsError::AuditUnavailable));
    *audit.refuse_from.lock().unwrap() = None;
    assert_eq!(apps.settle_unrecorded(), Ok(1));
    assert_eq!(apps.settle_unrecorded(), Ok(0));
    assert_eq!(removals(&audit), std::slice::from_ref(&by_the_block));
    let operations: Vec<String> = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| {
            matches!(
                record.event,
                AppsEvent::UninstallRequested { .. } | AppsEvent::Uninstalled
            )
        })
        .map(|record| record.operation_id.clone())
        .collect();
    assert_eq!(
        operations[0], operations[1],
        "the outcome is the operation's"
    );

    let (folder, audit, _) = removed_unrecorded(true).await;
    let apps = reopened(&folder, &audit);
    assert_eq!(
        rule(&apps, "b1", true).await,
        Ok(vec!["notes".to_owned()]),
        "the block asked again records the removal and names the app"
    );
    assert_eq!(removals(&audit), [by_the_block]);

    let by_the_person = [("u1".to_owned(), owner(), AppsCause::CallerRequested)];
    let (folder, audit, _) = removed_unrecorded(false).await;
    let apps = reopened(&folder, &audit);
    assert_eq!(
        apps.uninstall(owner(), None, "u1".into(), id("notes"))
            .await,
        Ok("notes".to_owned()),
        "the uninstall asked again is answered once its record is kept"
    );
    assert_eq!(removals(&audit), by_the_person);
    assert_eq!(
        apps.uninstall(owner(), None, "u2".into(), id("notes"))
            .await,
        Err(AppsError::NotInstalled)
    );

    let (folder, audit, package) = removed_unrecorded(false).await;
    let apps = reopened(&folder, &audit);
    let digest = apps.review(&package).await.unwrap().digest;
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(
        apps.install(
            owner(),
            "i2".into(),
            &package,
            &digest,
            SetupChoice::default()
        )
        .await,
        Err(AppsError::AuditUnavailable)
    );
    assert!(apps.installed().await.unwrap().is_empty());
    *audit.refuse_from.lock().unwrap() = None;
    install_from(&apps, &package, &digest).await;
    assert_eq!(removals(&audit), by_the_person);
    let after: Vec<AppsEvent> = events(&audit);
    let gone = after
        .iter()
        .position(|event| *event == AppsEvent::Uninstalled);
    let back = after
        .iter()
        .rposition(|event| matches!(event, AppsEvent::InstallRequested { .. }));
    assert!(
        gone < back,
        "the removal is recorded before the new install"
    );
}

struct Later;

impl nessa_auth_ports::application::ports::Clock for Later {
    fn unix_milliseconds(&self) -> u64 {
        86_400_000
    }
}

#[test]
fn spec_plugin_006_a_removal_recorded_twice_is_one_record() {
    use nessa_gateway_work::installed_apps::DurableAppsAudit;
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("audit");
    let removal = AppsRecord {
        operation_id: "op".into(),
        request_id: "b1".into(),
        app_id: "notes".into(),
        caller: owner(),
        cause: AppsCause::SourceBlocked {
            source: source("example.com"),
        },
        event: AppsEvent::Uninstalled,
    };
    let first = DurableAppsAudit::new(directory.clone(), Arc::new(Noon));
    let again = DurableAppsAudit::new(directory.clone(), Arc::new(Later));
    first.record(&removal).unwrap();
    again.record(&removal).unwrap();
    assert!(again
        .record(&AppsRecord {
            request_id: "b2".into(),
            ..removal
        })
        .is_err());
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    let kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("app-op-uninstalled.json")).unwrap())
            .unwrap();
    assert_eq!(kept["cause"], "source_blocked");
    assert_eq!(kept["blockedSource"], "example.com");
    assert_eq!(kept["initiator"]["principalId"], "owner");
}

#[tokio::test]
async fn spec_plugin_006_approval_needs_source() {
    use nessa_apps_core::update::VersionTrust;
    let (_folder, apps, audit) = apps();
    let local = apps
        .starter("notes".into(), "1.0.0".into(), None)
        .await
        .unwrap();
    assert_eq!(
        approve(&apps, "a1".into(), &local.package).await,
        Err(AppsError::SourceMissing)
    );
    assert!(events(&audit).is_empty(), "nothing is recorded or kept");
    assert_eq!(
        apps.review(&local.package).await.unwrap().trust,
        VersionTrust::Local
    );
    let vouched = sourced(&local.package, "apps.example.com");
    assert_eq!(
        rule(&apps, "b1", true).await,
        Ok(vec![]),
        "a block does not decide whether a version can be approved"
    );
    assert_eq!(approve(&apps, "a2".into(), &vouched).await, Ok(true));
    assert_eq!(
        apps.review(&vouched).await.unwrap().trust,
        VersionTrust::Blocked
    );
    assert_eq!(rule(&apps, "b2", false).await, Ok(vec![]));
    assert_eq!(
        apps.review(&vouched).await.unwrap().trust,
        VersionTrust::ApprovedByTeam
    );
    assert!(apps
        .catalogue()
        .await
        .unwrap()
        .iter()
        .any(|entry| entry.app_id == "notes" && entry.trust == VersionTrust::ApprovedByTeam));
}

fn version_5_store(folder: &std::path::Path) -> std::path::PathBuf {
    let root = folder.join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("apps.sqlite3");
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(include_str!(
            "../../nessa-app-package/tests/fixtures/installed_store_v5.sql"
        ))
        .unwrap();
    path
}

fn stored_manifest(package: &InlinePackage) -> Vec<u8> {
    nessa_app_package::admit_inline_package(package)
        .unwrap()
        .manifest()
        .json()
        .to_vec()
}

fn older_team_install(folder: &std::path::Path, package: &InlinePackage) {
    let path = version_5_store(folder);
    let verified = nessa_app_package::admit_inline_package(package).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES ('notes', ?1)",
            [verified.manifest().json()],
        )
        .unwrap();
    for (name, bytes) in verified.assets() {
        connection
            .execute(
                "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES ('notes', ?1, ?2)",
                rusqlite::params![name, bytes],
            )
            .unwrap();
    }
    connection
        .execute(
            "INSERT INTO installed_app_setup (app_id, install_id, step, generation, trust)
             VALUES ('notes', 'install-notes', 3, 0, 'team')",
            [],
        )
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_005_an_older_stores_team_app_without_a_source_asks_at_its_update() {
    use nessa_apps_core::update::VersionTrust;
    use nessa_installed_apps::application::UpdateOutcome;
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let (next, _) = version_of(
        &starter,
        "1.1.0",
        &["sessions.read"],
        &[],
        Some("apps.example.com"),
    )
    .await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    let audit = Arc::new(Kept::default());
    let apps = reopened(&folder, &audit);
    assert_eq!(approve(&apps, "a1".into(), &next).await, Ok(true));
    let answered = apps
        .update(owner(), Some(&Chats::default()), "u1".into(), &next, None)
        .await
        .unwrap();
    let UpdateOutcome::Asked { review, .. } = answered else {
        panic!("the update installed without asking: {answered:?}");
    };
    assert_eq!(review.trust, VersionTrust::ApprovedByTeam);
    assert_eq!(apps.installed().await.unwrap()[0].package_version, "1.0.0");
}

fn asked_before_rights(folder: &std::path::Path, asked: &str, off: &str) {
    let connection =
        rusqlite::Connection::open(folder.join("private").join("apps.sqlite3")).unwrap();
    connection
        .execute(
            "UPDATE installed_apps SET manifest = CAST(json_set(CAST(manifest AS TEXT),
                 '$.requestedCapabilities', json(?1)) AS BLOB)",
            [asked],
        )
        .unwrap();
    connection
        .execute("UPDATE installed_app_setup SET turned_off = ?1", [off])
        .unwrap();
}

#[tokio::test]
async fn spec_appright_006_an_update_asks_for_a_right_the_old_names_did_not_give() {
    use nessa_installed_apps::application::UpdateOutcome;
    use nessa_types::app_rights::PluginRight;
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let asks = ["artifacts.change", "sessions.change", "issues.change"];
    let (next, _) = version_of(&starter, "1.1.0", &asks, &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    asked_before_rights(folder.path(), r#"["artifacts","issues","tabs"]"#, "[]");
    let apps = reopened(&folder, &Arc::new(Kept::default()));
    let answered = apps
        .update(owner(), Some(&Chats::default()), "u1".into(), &next, None)
        .await
        .unwrap();
    let UpdateOutcome::Asked {
        added, turned_off, ..
    } = answered
    else {
        panic!("the update installed without asking: {answered:?}");
    };
    assert_eq!(added, [PluginRight::SessionsChange]);
    assert_eq!(turned_off, []);
}

#[tokio::test]
async fn spec_appright_006_a_rewrite_of_old_permissions_is_recorded_once_before_a_change() {
    use nessa_types::app_rights::PluginRight;
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    asked_before_rights(folder.path(), r#"["list","read","send"]"#, r#"["read"]"#);
    let audit = Arc::new(Kept::default());
    let apps = reopened(&folder, &audit);
    let turn = || {
        apps.set_permission(
            owner(),
            None,
            "p1".into(),
            id("notes"),
            PluginRight::SessionsChange,
            true,
        )
    };
    let words = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    let both = words(&["sessions.change", "sessions.read"]);
    let renamed = AppsEvent::PermissionsRenamed {
        install_id: "install-notes".into(),
        requested: (words(&["list", "read", "send"]), both.clone()),
        turned_off: (words(&["read"]), both),
    };
    let held = apps.permissions(id("notes")).await.unwrap();
    assert_eq!(held.on(), []);
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(turn().await, Err(AppsError::AuditUnavailable));
    assert_eq!(apps.permissions(id("notes")).await.unwrap(), held);
    *audit.refuse_from.lock().unwrap() = None;
    assert_eq!(turn().await.unwrap().turned_off, []);
    assert_eq!(apps.settle_unrecorded(), Ok(0));
    let events = events(&audit);
    let at = |wanted: &dyn Fn(&AppsEvent) -> bool| {
        events
            .iter()
            .enumerate()
            .filter(|(_, event)| wanted(event))
            .map(|(at, _)| at)
            .collect::<Vec<_>>()
    };
    let rewritten = at(&|event| *event == renamed);
    let asked = at(&|event| matches!(event, AppsEvent::PermissionChangeRequested { .. }));
    assert_eq!(rewritten.len(), 1, "{events:?}");
    assert!(rewritten < asked, "{events:?}");
}

fn lowered() -> AppsEvent {
    AppsEvent::TrustLowered {
        install_id: "install-notes".into(),
        package_version: Some("1.0.0".into()),
        before: "team",
        after: "local",
    }
}

#[tokio::test]
async fn spec_plugin_005_an_older_stores_lowered_trust_is_recorded_once() {
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    let audit = Arc::new(Kept::default());
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(
        reopened(&folder, &audit).settle_unrecorded(),
        Err(AppsError::AuditUnavailable)
    );
    *audit.refuse_from.lock().unwrap() = None;
    let apps = reopened(&folder, &audit);
    assert_eq!(apps.settle_unrecorded(), Ok(1));
    assert_eq!(apps.settle_unrecorded(), Ok(0));
    let records = audit.records.lock().unwrap().clone();
    let [record] = records.as_slice() else {
        panic!("one record was expected: {records:?}");
    };
    assert_eq!(
        (record.app_id.as_str(), &record.cause, &record.event),
        ("notes", &AppsCause::StoreUpgraded, &lowered())
    );

    let directory = folder.path().join("audit");
    for start in ["first", "again"] {
        let held = folder.path().join(start);
        nessa_local_storage::create_directory(&held).unwrap();
        older_team_install(&held, &first);
        let apps = InstalledApps::new(
            Box::new(SqliteAppStore::open(&held.join("private").join("apps.sqlite3")).unwrap()),
            Arc::new(nessa_gateway_work::installed_apps::DurableAppsAudit::new(
                directory.clone(),
                Arc::new(Noon),
            )),
            versions(),
            listing_fits,
            catalogue_fits,
        );
        assert_eq!(apps.settle_unrecorded(), Ok(1));
    }
    let kept: Vec<serde_json::Value> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|file| serde_json::from_slice(&std::fs::read(file.unwrap().path()).unwrap()).unwrap())
        .collect();
    let [kept] = kept.as_slice() else {
        panic!("one durable record was expected: {kept:?}");
    };
    assert_eq!(kept["kind"], "app_trust");
    assert_eq!(kept["phase"], "trust_lowered");
    assert_eq!(
        kept["operationId"],
        "store-upgrade-6-trust-notes-install-notes"
    );
    assert_eq!(kept["cause"], "store_upgraded");
    assert_eq!(kept["initiator"], serde_json::json!({ "kind": "system" }));
    assert_eq!(
        kept["details"],
        serde_json::json!({
            "installId": "install-notes",
            "packageVersion": "1.0.0",
            "before": "team",
            "after": "local",
        })
    );
}

#[tokio::test]
async fn spec_plugin_005_lowered_trust_is_recorded_before_the_app_changes() {
    let (_starting, starter, _) = apps();
    let (first, first_digest) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let (next, _) = version_of(&starter, "1.1.0", &["sessions.read"], &[], None).await;
    for change in ["install", "update", "uninstall"] {
        let folder = tempfile::tempdir().unwrap();
        older_team_install(folder.path(), &first);
        let audit = Arc::new(Kept::default());
        let apps = reopened(&folder, &audit);
        let asked = || async {
            let chats = Chats::default();
            match change {
                "install" => apps
                    .install(
                        owner(),
                        "c1".into(),
                        &first,
                        &first_digest,
                        SetupChoice::default(),
                    )
                    .await
                    .map(drop),
                "update" => apps
                    .update(owner(), Some(&chats), "c1".into(), &next, None)
                    .await
                    .map(drop),
                _ => apps
                    .uninstall(owner(), Some(&chats), "c1".into(), id("notes"))
                    .await
                    .map(drop),
            }
        };
        *audit.refuse_from.lock().unwrap() = Some(0);
        assert_eq!(asked().await, Err(AppsError::AuditUnavailable), "{change}");
        assert_eq!(
            apps.installed().await.unwrap()[0].package_version,
            "1.0.0",
            "{change}"
        );
        *audit.refuse_from.lock().unwrap() = None;
        assert_eq!(asked().await, Ok(()), "{change}");
        assert_eq!(apps.settle_unrecorded(), Ok(0), "{change}");
        let events = events(&audit);
        assert_eq!(events[0], lowered(), "{change}: {events:?}");
        assert!(events.len() > 1, "{change}");
        assert_eq!(
            events.iter().filter(|event| **event == lowered()).count(),
            1,
            "{change}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_005_an_uninstall_that_cannot_record_lowered_trust_still_stops_the_app() {
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    let audit = Arc::new(Kept::default());
    let apps = reopened(&folder, &audit);
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    *audit.refuse_from.lock().unwrap() = Some(0);
    assert_eq!(
        apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"))
            .await,
        Err(AppsError::AuditUnavailable)
    );
    assert!(chats.is_fenced("app:owner:notes"));
    assert!(chats.of("app:owner:notes").is_empty());
    assert_eq!(apps.installed().await.unwrap().len(), 1);
}

#[tokio::test]
async fn spec_plugin_005_an_app_is_not_removed_while_its_lowered_trust_is_owed() {
    let (_starting, starter, _) = apps();
    let (first, _) = version_of(&starter, "1.0.0", &["sessions.read"], &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    older_team_install(folder.path(), &first);
    let audit = Arc::new(Kept::default());
    let apps = reopened(&folder, &audit);
    let chats = Chats::default();
    chats.hold("app:owner:notes", "n1", true);
    *audit.refuse_once_at.lock().unwrap() = Some(0);
    let uninstall = || apps.uninstall(owner(), Some(&chats), "u1".into(), id("notes"));
    assert_eq!(uninstall().await, Err(AppsError::AuditUnavailable));
    assert!(chats.of("app:owner:notes").is_empty());
    assert_eq!(apps.installed().await.unwrap().len(), 1);
    assert!(!events(&audit).contains(&lowered()));

    assert_eq!(uninstall().await, Ok("notes".into()));
    let events = events(&audit);
    let settled = events.iter().position(|event| *event == lowered());
    let asked = events
        .iter()
        .position(|event| matches!(event, AppsEvent::UninstallRequested { .. }));
    assert!(settled.is_some() && settled < asked, "{events:?}");
    assert_eq!(
        events.iter().filter(|event| **event == lowered()).count(),
        1
    );
}

#[tokio::test]
async fn spec_plugin_018_two_drops_of_one_version_are_two_records() {
    let (_starting, starter, _) = apps();
    let (package, digest) = version_of(&starter, "1.0.0", &[], &[], None).await;
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("audit");
    let recorded = || {
        std::fs::read_dir(&directory).map_or(0, |records| {
            records
                .map(|record| {
                    let text = std::fs::read(record.unwrap().path()).unwrap();
                    let record: serde_json::Value = serde_json::from_slice(&text).unwrap();
                    assert_eq!(record["details"]["digest"], digest);
                })
                .count()
        })
    };
    let settle = |path: &std::path::Path| {
        InstalledApps::new(
            Box::new(SqliteAppStore::open(path).unwrap()),
            Arc::new(nessa_gateway_work::installed_apps::DurableAppsAudit::new(
                directory.clone(),
                Arc::new(Noon),
            )),
            versions(),
            listing_fits,
            catalogue_fits,
        )
        .settle_unrecorded()
    };
    let approved_again = |folder: &std::path::Path| {
        nessa_local_storage::create_directory(folder).unwrap();
        let path = version_5_store(folder);
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute(
                "INSERT INTO team_approved_packages (app_id, digest, manifest)
                 VALUES ('notes', ?1, ?2)",
                rusqlite::params![digest, stored_manifest(&package)],
            )
            .unwrap();
        path
    };
    let first = folder.path().join("first");
    nessa_local_storage::create_directory(&first).unwrap();
    assert_eq!(settle(&older_store(&first, &digest)), Ok(1));
    assert_eq!(recorded(), 1);
    assert_eq!(
        settle(&approved_again(&folder.path().join("second"))),
        Ok(1)
    );
    assert_eq!(recorded(), 2, "the version dropped again is a new record");
    assert_eq!(settle(&approved_again(&folder.path().join("third"))), Ok(1));
    assert_eq!(
        recorded(),
        2,
        "the same drop recorded again is the same record"
    );
}

#[tokio::test]
async fn spec_plugin_006_an_outcome_that_cannot_be_recorded_holds_up_no_other() {
    let (folder, audit, _) = removed_unrecorded(false).await;
    let database = folder.path().join("private").join("apps.sqlite3");
    let connection = rusqlite::Connection::open(&database).unwrap();
    for app in ["calendar", "tasks"] {
        connection
            .execute(
                "INSERT INTO team_approvals_dropped (app_id, digest, store_version)
                 VALUES (?1, ?2, 6)",
                [app, &"a".repeat(64)],
            )
            .unwrap();
    }
    drop(connection);
    let apps = reopened(&folder, &audit);
    let before = events(&audit).len();
    *audit.refuse_once_at.lock().unwrap() = Some(before);
    assert_eq!(apps.settle_unrecorded(), Err(AppsError::AuditUnavailable));
    let settled: Vec<String> = audit.records.lock().unwrap()[before..]
        .iter()
        .map(|record| record.app_id.clone())
        .collect();
    assert_eq!(settled, ["tasks", "notes"]);
    assert_eq!(
        apps.settle_unrecorded(),
        Ok(1),
        "only the refused one is owed"
    );
    assert_eq!(
        audit.records.lock().unwrap().last().unwrap().app_id,
        "calendar"
    );
}

#[tokio::test]
async fn spec_companion_003_a_view_stands_beside_chats_while_declared_and_installed() {
    use nessa_types::app_rights::PluginRight;
    let (_folder, apps, _) = apps_with_credentials();
    let (plain, _) = version_of(&apps, "1.0.0", &["sessions.change"], &[], None).await;
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&STANDARD.decode(&plain.manifest_base64).unwrap()).unwrap();
    manifest["views"] = serde_json::json!([
        {"id": "phone", "title": "Phone", "places": ["focus"], "tools": [{
            "name": "tap",
            "description": "Tap the screen",
            "call": {"method": "records.put", "at": "key"},
        }]},
        {"id": "list", "title": "List", "places": ["pane"]},
    ]);
    manifest["tools"] = serde_json::json!([{
        "name": "find",
        "description": "Find a person",
        "call": {"method": "messages.findPeople"},
    }]);
    let package = InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: plain.assets.clone(),
    };
    let digest = apps.review(&package).await.unwrap().digest;
    let asked = ["phone", "list", "other"].map(|view| (id("notes"), view.to_owned()));
    let none = Ok(vec![false; 3]);
    assert_eq!(apps.stand_beside_chats(&asked).await, none);
    let mut changes = apps.changes();
    live_notes(&apps, &package, &digest, vec![]).await;
    assert!(changes.has_changed().unwrap());
    let stand = apps.stand_beside_chats(&asked).await;
    assert_eq!(stand, Ok(vec![true, false, false]));
    let lent = apps.lent_by(&asked).await.unwrap();
    let names = lent
        .iter()
        .map(|tools| tools.iter().map(LentTool::name).collect::<Vec<_>>());
    assert_eq!(names.collect::<Vec<_>>(), [vec!["tap"], vec![], vec![]]);
    assert_eq!(apps.lend_everywhere().await, Ok(vec![id("notes")]));
    let everywhere = apps.lent_everywhere_by(&[id("notes"), id("other")]).await;
    let everywhere = everywhere.unwrap();
    assert_eq!(everywhere[0][0].name(), "find");
    assert!(everywhere[1].is_empty());

    changes.borrow_and_update();
    apps.set_permission(
        owner(),
        None,
        "permission".to_owned(),
        id("notes"),
        PluginRight::SessionsChange,
        false,
    )
    .await
    .unwrap();
    assert!(changes.has_changed().unwrap());

    changes.borrow_and_update();
    apps.uninstall(owner(), None, "u1".into(), id("notes"))
        .await
        .unwrap();
    assert!(changes.has_changed().unwrap());
    assert_eq!(apps.stand_beside_chats(&asked).await, none);
    assert_eq!(apps.lent_by(&asked).await, Ok(vec![vec![]; 3]));
    assert_eq!(apps.lend_everywhere().await, Ok(vec![]));
}
