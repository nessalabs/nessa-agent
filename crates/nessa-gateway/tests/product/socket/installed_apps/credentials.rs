use super::*;
use nessa_apps_core::source::AppSource;
use nessa_auth::application::app_credential::{
    AppCredentialSnapshot, AppCredentials, AppRights,
};
use nessa_auth::application::ports::{AccessError, CredentialEvidence, PortFuture};
use nessa_auth::domain::{AudienceId, CredentialId};
use nessa_installed_apps::application::{
    AppCredentialAuthority, AppsCaller, AppsCause, AppsEvent, CredentialRefusal,
    IssuedAppCredential,
};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Store {
    issued: Mutex<Vec<(String, Vec<PluginRight>)>>,
    revoked: Mutex<Vec<String>>,
    revoke_fails: AtomicBool,
}

impl AppCredentials for Store {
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
        _: &'a OrganizationId,
        _: &'a PrincipalId,
        _: u64,
    ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
        Box::pin(async { Ok(None) })
    }
}

impl AppCredentialAuthority for Store {
    fn issue<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: String,
        app: ExtensionAppId,
        rights: AppRights,
    ) -> PortFuture<'a, IssuedAppCredential, CredentialRefusal> {
        let rights: Vec<_> = rights.iter().collect();
        self.issued
            .lock()
            .unwrap()
            .push((app.as_str().to_owned(), rights.clone()));
        Box::pin(async move {
            Ok(IssuedAppCredential {
                credential_id: "app-1".into(),
                secret: "app-1.secret".into(),
                expires_at: 99,
                rights,
            })
        })
    }
    fn revoke_all<'a>(
        &'a self,
        _: String,
        _: String,
        _: String,
        app: ExtensionAppId,
    ) -> PortFuture<'a, usize, CredentialRefusal> {
        let fails = self.revoke_fails.load(Ordering::SeqCst);
        if !fails {
            self.revoked.lock().unwrap().push(app.as_str().to_owned());
        }
        Box::pin(async move {
            if fails {
                Err(CredentialRefusal::Unavailable)
            } else {
                Ok(1)
            }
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

struct Fixture {
    state: Window,
    session: AuthenticatedSession,
    kept: Arc<Kept>,
    store: Arc<Store>,
    _folder: tempfile::TempDir,
}

async fn fixture() -> Fixture {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let kept = Arc::new(Kept::default());
    let store = Arc::new(Store::default());
    let apps = InstalledApps::new(
        Box::new(SqliteAppStore::open(&root.join("apps.sqlite3")).unwrap()),
        kept.clone(),
        Arc::new(CedarAppVersionPolicy::new().unwrap()),
        listing_fits,
        catalogue_fits,
    )
    .with_credentials(store.clone());
    let (state, authority) = super::fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::MANAGE,
    );
    let state = connected(state.with_apps(Arc::new(apps)));
    let session = authenticate(&state.state).await;
    Fixture {
        state,
        session,
        kept,
        store,
        _folder: folder,
    }
}

impl Fixture {
    async fn call(&self, method: &str, params: Value) -> OutgoingMessage {
        dispatch(&self.state, &self.session, with("1", method, params)).await
    }

    async fn install(&self, app: &str, requested: &[&str]) -> Value {
        self.install_off(app, requested, &[]).await
    }

    async fn install_off(&self, app: &str, requested: &[&str], off: &[&str]) -> Value {
        self.install_with(app, requested, off, None).await
    }

    async fn install_with(
        &self,
        app: &str,
        requested: &[&str],
        off: &[&str],
        source: Option<&str>,
    ) -> Value {
        let made = payload(
            self.call(
                "plugins.createStarter",
                json!({ "pluginId": app, "packageVersion": "1.0.0" }),
            )
            .await,
        );
        let engine = base64::engine::general_purpose::STANDARD;
        let mut manifest: Value = serde_json::from_slice(
            &engine
                .decode(made["package"]["manifest"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        manifest["requestedCapabilities"] = json!(requested);
        if let Some(source) = source {
            manifest["source"] = json!(source);
        }
        let mut package = made["package"].clone();
        package["manifest"] = json!(engine.encode(serde_json::to_vec(&manifest).unwrap()));
        let review = payload(
            self.call("plugins.review", json!({ "package": package }))
                .await,
        );
        payload(
            self.call(
                "plugins.install",
                json!({ "requestId": format!("i-{app}"), "package": package, "reviewedDigest": review["digest"], "turnedOff": off }),
            )
            .await,
        );
        review
    }
}

#[test]
fn the_credential_methods_are_admitted_as_plugins_manage() {
    for method in ["plugins.issueCredential", "plugins.revokeCredentials"] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_019_a_sign_in_is_issued_only_for_the_version_named() {
    let fixture = fixture().await;
    let review = fixture.install("notes", &["sessions.read"]).await;
    let issue = |request: &str, digest: Value| {
        fixture.call(
            "plugins.issueCredential",
            json!({ "requestId": request, "pluginId": "notes", "digest": digest }),
        )
    };
    assert_eq!(
        code_of(issue("c1", json!("0".repeat(64))).await),
        "plugin_review_stale"
    );
    assert!(fixture.store.issued.lock().unwrap().is_empty());
    assert!(fixture.store.revoked.lock().unwrap().is_empty());
    let issued = payload(issue("c2", review["digest"].clone()).await);
    assert_eq!(issued["capabilities"], json!(["sessions.read"]));
}

#[tokio::test]
async fn spec_plugin_002_a_permission_turned_off_on_the_sheet_is_never_issued() {
    let fixture = fixture().await;
    fixture
        .install_off(
            "notes",
            &["sessions.read", "sessions.change"],
            &["sessions.change", "issues.read"],
        )
        .await;
    let issued = payload(
        fixture
            .call(
                "plugins.issueCredential",
                json!({ "requestId": "c1", "pluginId": "notes" }),
            )
            .await,
    );
    assert_eq!(issued["capabilities"], json!(["sessions.read"]));
    assert!(fixture.store.revoked.lock().unwrap().is_empty());
    assert!(fixture.kept.0.lock().unwrap().iter().any(|record| matches!(
        &record.event,
        AppsEvent::InstallRequested { trust: "local", turned_off, .. } if turned_off == &["sessions.change"]
    )));
}

#[tokio::test]
async fn spec_plugin_014_a_permission_change_whose_revoke_fails_is_recorded_failed() {
    let fixture = fixture().await;
    fixture
        .install("notes", &["sessions.read", "sessions.change"])
        .await;
    fixture.store.revoke_fails.store(true, Ordering::SeqCst);
    let refused = fixture
        .call(
            "plugins.setPermission",
            json!({ "requestId": "p1", "pluginId": "notes", "permission": "sessions.change", "on": false }),
        )
        .await;
    assert!(!code_of(refused).is_empty());
    let kept: Vec<AppsEvent> = fixture
        .kept
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.event.clone())
        .collect();
    assert!(
        kept.iter().any(|event| matches!(
            event,
            AppsEvent::PermissionChangeFailed {
                permission: "sessions.change",
                before: true,
                on: false,
                stored: false,
                ..
            }
        )),
        "{kept:?}"
    );
    assert!(!kept
        .iter()
        .any(|event| matches!(event, AppsEvent::PermissionChanged { .. })));
}

#[tokio::test]
async fn spec_appright_004_no_right_stays_on_without_what_it_gives() {
    let fixture = fixture().await;
    let asked = ["sessions.read", "sessions.change", "sessions.change.everywhere"];
    fixture.install_off("notes", &asked, &["sessions.read"]).await;
    let off = json!(["sessions.read", "sessions.change", "sessions.change.everywhere"]);
    let held = payload(
        fixture
            .call("plugins.getPermissions", json!({ "pluginId": "notes" }))
            .await,
    );
    assert_eq!(held["turnedOff"], off);
    for (permission, on, left, also) in [
        (
            "sessions.change",
            true,
            json!(["sessions.change.everywhere"]),
            &["sessions.read"][..],
        ),
        ("sessions.change.everywhere", true, json!([]), &[][..]),
        (
            "sessions.read",
            false,
            off.clone(),
            &["sessions.change", "sessions.change.everywhere"][..],
        ),
    ] {
        let answered = payload(
            fixture
                .call(
                    "plugins.setPermission",
                    json!({ "requestId": permission, "pluginId": "notes", "permission": permission, "on": on }),
                )
                .await,
        );
        assert_eq!(answered["turnedOff"], left, "{permission}");
        let records = fixture.kept.0.lock().unwrap();
        assert!(
            records.iter().any(|record| matches!(
                &record.event,
                AppsEvent::PermissionChanged { permission: named, also: moved, .. }
                    if *named == permission && moved == also
            )),
            "{permission}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_013_installing_again_with_other_choices_is_not_a_retry() {
    let fixture = fixture().await;
    let review = fixture
        .install_off("notes", &["sessions.read", "sessions.change"], &["sessions.change"])
        .await;
    let starter = payload(
        fixture
            .call(
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            )
            .await,
    );
    let engine = base64::engine::general_purpose::STANDARD;
    let mut manifest: Value = serde_json::from_slice(
        &engine
            .decode(starter["package"]["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    manifest["requestedCapabilities"] = json!(["sessions.read", "sessions.change"]);
    let mut package = starter["package"].clone();
    package["manifest"] = json!(engine.encode(serde_json::to_vec(&manifest).unwrap()));
    let other = fixture
        .call(
            "plugins.install",
            json!({ "requestId": "i-again", "package": package, "reviewedDigest": review["digest"], "turnedOff": [] }),
        )
        .await;
    assert_eq!(code_of(other), "plugin_exists");
    let same = payload(
        fixture
            .call(
                "plugins.install",
                json!({ "requestId": "i-notes", "package": package, "reviewedDigest": review["digest"], "turnedOff": ["sessions.change"] }),
            )
            .await,
    );
    assert_eq!(same["plugin"]["pluginId"], json!("notes"));
}

#[tokio::test]
async fn spec_plugin_002_a_permission_turned_off_revokes_and_is_not_issued_again() {
    let fixture = fixture().await;
    fixture
        .install("notes", &["sessions.read", "sessions.change"])
        .await;
    assert_eq!(
        payload(
            fixture
                .call(
                    "plugins.setPermission",
                    json!({ "requestId": "p1", "pluginId": "notes", "permission": "sessions.change", "on": false }),
                )
                .await
        ),
        json!({ "requestId": "p1", "turnedOff": ["sessions.change"] })
    );
    assert_eq!(*fixture.store.revoked.lock().unwrap(), vec!["notes"]);
    let kept: Vec<AppsEvent> = fixture
        .kept
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.event.clone())
        .collect();
    let asked = kept.iter().position(|event| {
        *event
            == AppsEvent::PermissionChangeRequested {
                permission: "sessions.change",
                before: true,
                on: false,
                also: vec![],
            }
    });
    let changed = kept.iter().position(|event| {
        matches!(
            event,
            AppsEvent::PermissionChanged {
                permission: "sessions.change",
                before: true,
                on: false,
                generation: 1,
                ..
            }
        )
    });
    assert!(asked.is_some() && asked < changed, "{kept:?}");
    let issued = payload(
        fixture
            .call(
                "plugins.issueCredential",
                json!({ "requestId": "c1", "pluginId": "notes" }),
            )
            .await,
    );
    assert_eq!(issued["capabilities"], json!(["sessions.read"]));
    assert_eq!(
        payload(
            fixture
                .call(
                    "plugins.setPermission",
                    json!({ "requestId": "p2", "pluginId": "notes", "permission": "sessions.change", "on": true }),
                )
                .await
        ),
        json!({ "requestId": "p2", "turnedOff": [] })
    );
}

#[tokio::test]
async fn spec_plugin_019_permissions_answers_what_was_asked_for_and_what_is_off() {
    let fixture = fixture().await;
    fixture
        .install_off(
            "notes",
            &["sessions.change", "sessions.read", "sessions.change.everywhere"],
            &["sessions.change.everywhere"],
        )
        .await;
    fixture.install("quiet", &[]).await;
    let read =
        |app: &'static str| fixture.call("plugins.getPermissions", json!({ "pluginId": app }));
    assert_eq!(
        payload(read("notes").await),
        json!({ "requested": ["sessions.read", "sessions.change", "sessions.change.everywhere"], "turnedOff": ["sessions.change.everywhere"] })
    );
    for (request, on, off) in [
        ("p1", true, json!([])),
        ("p2", false, json!(["sessions.change.everywhere"])),
    ] {
        payload(
            fixture
                .call(
                    "plugins.setPermission",
                    json!({ "requestId": request, "pluginId": "notes", "permission": "sessions.change.everywhere", "on": on }),
                )
                .await,
        );
        assert_eq!(payload(read("notes").await)["turnedOff"], off);
        let issued = payload(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": format!("c-{request}"), "pluginId": "notes" }),
                )
                .await,
        );
        let mut wanted = vec!["sessions.read", "sessions.change"];
        wanted.extend(on.then_some("sessions.change.everywhere"));
        assert_eq!(issued["capabilities"], json!(wanted));
    }
    assert_eq!(
        payload(read("quiet").await),
        json!({ "requested": [], "turnedOff": [] })
    );
    assert_eq!(code_of(read("gone").await), "plugin_not_installed");
}

#[tokio::test]
async fn spec_plugin_019_a_permission_the_app_did_not_ask_for_is_refused() {
    let fixture = fixture().await;
    fixture.install("notes", &["sessions.read"]).await;
    let recorded = fixture.kept.0.lock().unwrap().len();
    for on in [true, false] {
        let refused = fixture
            .call(
                "plugins.setPermission",
                json!({ "requestId": "p1", "pluginId": "notes", "permission": "sessions.change.everywhere", "on": on }),
            )
            .await;
        assert_eq!(code_of(refused), "plugin_permission_not_requested");
    }
    assert_eq!(fixture.kept.0.lock().unwrap().len(), recorded);
    assert!(fixture.store.revoked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_installed_app_is_issued_exactly_what_its_package_requests() {
    let fixture = fixture().await;
    let review = fixture
        .install("notes", &["sessions.change", "sessions.read", "issues.read"])
        .await;
    assert_eq!(
        review["requestedCapabilities"],
        json!(["sessions.read", "sessions.change", "issues.read"])
    );
    let issued = payload(
        fixture
            .call(
                "plugins.issueCredential",
                json!({ "requestId": "c1", "pluginId": "notes" }),
            )
            .await,
    );
    assert_eq!(
        issued,
        json!({
            "requestId": "c1",
            "pluginId": "notes",
            "credentialId": "app-1",
            "credential": "app-1.secret",
            "expiresAtSeconds": 99,
            "capabilities": ["sessions.read", "sessions.change", "issues.read"],
        })
    );
    assert_eq!(
        *fixture.store.issued.lock().unwrap(),
        vec![(
            "notes".to_owned(),
            vec![
                PluginRight::SessionsRead,
                PluginRight::SessionsChange,
                PluginRight::IssuesRead
            ]
        )]
    );
    assert!(fixture.kept.0.lock().unwrap().iter().any(|record| matches!(
        &record.event,
        AppsEvent::CredentialIssued { credential_id, .. } if credential_id == "app-1"
    )));
}

#[tokio::test]
async fn a_credential_whose_record_is_lost_is_taken_back_and_reported() {
    let fixture = fixture().await;
    fixture.install("notes", &["sessions.read"]).await;
    fixture.kept.1.store(true, Ordering::SeqCst);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": "c1", "pluginId": "notes" }),
                )
                .await
        ),
        "audit_unavailable"
    );
    assert_eq!(fixture.store.issued.lock().unwrap().len(), 1);
    assert_eq!(*fixture.store.revoked.lock().unwrap(), vec!["notes"]);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.revokeCredentials",
                    json!({ "requestId": "r1", "pluginId": "notes" }),
                )
                .await
        ),
        "audit_unavailable"
    );
    assert_eq!(fixture.store.revoked.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn an_app_not_installed_or_asking_nothing_is_issued_nothing() {
    let fixture = fixture().await;
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": "c1", "pluginId": "notes" }),
                )
                .await
        ),
        "plugin_not_installed"
    );
    fixture.install("notes", &[]).await;
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": "c2", "pluginId": "notes" }),
                )
                .await
        ),
        "plugin_requests_nothing"
    );
    assert!(fixture.store.issued.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_plugin_006_registry_lists_source() {
    let fixture = fixture().await;
    let review = fixture
        .install_with("notes", &["sessions.read"], &[], Some("apps.example.com"))
        .await;
    assert_eq!(review["source"], json!("apps.example.com"));
    let local = fixture.install("calendar", &["sessions.read"]).await;
    assert_eq!(local.get("source"), None);
    assert_eq!(
        payload(fixture.call("plugins.list", json!({})).await),
        json!({ "items": [
            {
                "pluginId": "calendar",
                "packageVersion": "1.0.0",
                "digest": local["digest"],
                "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
                "commands": [],
                "sessions": 0,
                "running": 0,
                "setup": { "step": "live", "trust": "local" },
            },
            {
                "pluginId": "notes",
                "packageVersion": "1.0.0",
                "digest": review["digest"],
                "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
                "commands": [],
                "source": "apps.example.com",
                "sessions": 0,
                "running": 0,
                "setup": { "step": "live", "trust": "local" },
            },
        ] })
    );
}

#[tokio::test]
async fn spec_plugin_006_team_approves_version() {
    let fixture = fixture().await;
    let made = payload(
        fixture
            .call(
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            )
            .await,
    );
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a0", "pluginId": "notes", "digest": made["review"]["digest"], "approved": true, "package": made["package"] }),
                )
                .await
        ),
        "plugin_source_missing"
    );
    assert!(fixture.kept.0.lock().unwrap().is_empty());
    let engine = base64::engine::general_purpose::STANDARD;
    let mut manifest: Value = serde_json::from_slice(
        &engine
            .decode(made["package"]["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    manifest["source"] = json!("apps.example.com");
    let mut package = made["package"].clone();
    package["manifest"] = json!(engine.encode(serde_json::to_vec(&manifest).unwrap()));
    let review = payload(
        fixture
            .call("plugins.review", json!({ "package": package }))
            .await,
    );
    let digest = review["digest"].clone();
    assert_eq!(review["trust"], json!("local"));
    assert_eq!(
        payload(
            fixture
                .call(
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package }),
                )
                .await
        ),
        json!({ "requestId": "a1", "changed": true })
    );
    let reviewed = payload(
        fixture
            .call("plugins.review", json!({ "package": package }))
            .await,
    );
    assert_eq!(reviewed["trust"], json!("team"));
}

#[tokio::test]
async fn spec_plugin_006_block_ends_live_app() {
    let fixture = fixture().await;
    fixture
        .install_with("notes", &["sessions.read"], &[], Some("apps.example.com"))
        .await;
    fixture.install("calendar", &["sessions.read"]).await;
    fixture.store.revoke_fails.store(true, Ordering::SeqCst);
    let block = json!({ "requestId": "b1", "source": "example.com", "blocked": true });
    assert_eq!(
        code_of(
            fixture
                .call("plugins.setSourceBlocked", block.clone())
                .await
        ),
        "unavailable"
    );
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": "c1", "pluginId": "notes" }),
                )
                .await
        ),
        "plugin_blocked",
        "an app its block has not yet ended is issued nothing"
    );
    assert!(fixture.store.issued.lock().unwrap().is_empty());
    fixture.store.revoke_fails.store(false, Ordering::SeqCst);
    assert_eq!(
        payload(fixture.call("plugins.setSourceBlocked", block).await),
        json!({ "requestId": "b1", "ended": ["notes"] })
    );
    assert_eq!(*fixture.store.revoked.lock().unwrap(), vec!["notes"]);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.setSourceBlocked",
                    json!({ "requestId": "b1", "source": "example.org", "blocked": true }),
                )
                .await
        ),
        "request_reused"
    );
    let listed = payload(fixture.call("plugins.list", json!({})).await);
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
    assert_eq!(listed["items"][0]["pluginId"], json!("calendar"));
    assert!(fixture.kept.0.lock().unwrap().iter().any(|record| {
        record.app_id == "notes"
            && record.event == AppsEvent::Uninstalled
            && record.cause
                == AppsCause::SourceBlocked {
                    source: AppSource::new("example.com").unwrap(),
                }
    }));
}

#[tokio::test]
async fn spec_plugin_006_half_removed_stays_refused() {
    let fixture = fixture().await;
    fixture.install("notes", &["sessions.read"]).await;
    fixture.kept.1.store(true, Ordering::SeqCst);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.uninstall",
                    json!({ "requestId": "u1", "pluginId": "notes" }),
                )
                .await
        ),
        "audit_unavailable"
    );
    fixture.kept.1.store(false, Ordering::SeqCst);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.issueCredential",
                    json!({ "requestId": "c1", "pluginId": "notes" }),
                )
                .await
        ),
        "plugin_not_installed"
    );
    assert!(fixture.store.issued.lock().unwrap().is_empty());
    payload(
        fixture
            .call(
                "plugins.uninstall",
                json!({ "requestId": "u1", "pluginId": "notes" }),
            )
            .await,
    );
    fixture.install("notes", &["sessions.read"]).await;
    payload(
        fixture
            .call(
                "plugins.issueCredential",
                json!({ "requestId": "c2", "pluginId": "notes" }),
            )
            .await,
    );
}

#[tokio::test]
async fn uninstalling_revokes_first_and_a_failed_revoke_keeps_the_app() {
    let fixture = fixture().await;
    let review = fixture.install("notes", &["sessions.read"]).await;
    fixture.store.revoke_fails.store(true, Ordering::SeqCst);
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.uninstall",
                    json!({ "requestId": "u1", "pluginId": "notes" }),
                )
                .await
        ),
        "unavailable"
    );
    assert_eq!(
        payload(fixture.call("plugins.list", json!({})).await),
        json!({ "items": [{
        "pluginId": "notes",
        "packageVersion": "1.0.0",
        "digest": review["digest"],
                "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
                "commands": [],
        "sessions": 0,
        "running": 0,
        "setup": { "step": "live", "trust": "local" },
    }] }),
        "an app that could still sign in is not removed"
    );
    fixture.store.revoke_fails.store(false, Ordering::SeqCst);
    payload(
        fixture
            .call(
                "plugins.uninstall",
                json!({ "requestId": "u2", "pluginId": "notes" }),
            )
            .await,
    );
    assert_eq!(*fixture.store.revoked.lock().unwrap(), vec!["notes"]);
    assert_eq!(
        payload(
            fixture
                .call(
                    "plugins.revokeCredentials",
                    json!({ "requestId": "r1", "pluginId": "calendar" }),
                )
                .await
        ),
        json!({ "requestId": "r1", "pluginId": "calendar", "revoked": 1 })
    );
}

#[tokio::test]
async fn spec_appright_004_a_call_that_names_no_choice_turns_nothing_wide_on() {
    let fixture = fixture().await;
    let made = payload(
        fixture
            .call(
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            )
            .await,
    );
    let engine = base64::engine::general_purpose::STANDARD;
    let first = json!(["sessions.read", "sessions.read.everywhere"]);
    let next = json!([
        "sessions.read",
        "sessions.read.everywhere",
        "issues.read.everywhere"
    ]);
    for (method, version, asks, off) in [
        (
            "plugins.install",
            "1.0.0",
            first,
            json!(["sessions.read.everywhere"]),
        ),
        (
            "plugins.update",
            "1.1.0",
            next,
            json!(["sessions.read.everywhere", "issues.read.everywhere"]),
        ),
    ] {
        let mut manifest: Value = serde_json::from_slice(
            &engine
                .decode(made["package"]["manifest"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        manifest["packageVersion"] = json!(version);
        manifest["requestedCapabilities"] = asks;
        let mut package = made["package"].clone();
        package["manifest"] = json!(engine.encode(serde_json::to_vec(&manifest).unwrap()));
        let review = payload(
            fixture
                .call("plugins.review", json!({ "package": package }))
                .await,
        );
        payload(
            fixture
                .call(
                    method,
                    json!({ "requestId": version, "package": package, "reviewedDigest": review["digest"] }),
                )
                .await,
        );
        let held = payload(
            fixture
                .call("plugins.getPermissions", json!({ "pluginId": "notes" }))
                .await,
        );
        assert_eq!(held["turnedOff"], off, "{method}");
    }
}

#[tokio::test]
async fn spec_plugin_005_local_update_asks_again() {
    let fixture = fixture().await;
    let first = fixture
        .install_off("notes", &["sessions.read", "sessions.change"], &["sessions.change"])
        .await;
    let made = payload(
        fixture
            .call(
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            )
            .await,
    );
    let engine = base64::engine::general_purpose::STANDARD;
    let mut manifest: Value = serde_json::from_slice(
        &engine
            .decode(made["package"]["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    manifest["packageVersion"] = json!("1.1.0");
    manifest["requestedCapabilities"] = json!(["sessions.read", "sessions.change"]);
    let mut package = made["package"].clone();
    package["manifest"] = json!(engine.encode(serde_json::to_vec(&manifest).unwrap()));
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.update",
                    json!({ "requestId": "u0", "package": package, "turnedOff": [] }),
                )
                .await
        ),
        "invalid_request",
        "what is off is the person's answer, given only with the digest they approved"
    );
    let asked = payload(
        fixture
            .call(
                "plugins.update",
                json!({ "requestId": "u1", "package": package }),
            )
            .await,
    );
    assert_eq!(asked["requestId"], json!("u1"));
    assert_eq!(asked["review"]["trust"], json!("local"));
    assert_eq!(asked["turnedOff"], json!(["sessions.change"]));
    assert_eq!(asked.get("plugin"), None);
    let digest = asked["review"]["digest"].clone();
    assert_ne!(digest, first["digest"]);
    let updated = payload(
        fixture
            .call(
                "plugins.update",
                json!({ "requestId": "u2", "package": package, "reviewedDigest": digest, "turnedOff": [] }),
            )
            .await,
    );
    assert_eq!(updated["plugin"]["digest"], digest);
    assert_eq!(updated["plugin"]["packageVersion"], json!("1.1.0"));
    assert_eq!(updated.get("turnedOff"), None);
    assert_eq!(
        payload(fixture.call("plugins.list", json!({})).await)["items"][0]["digest"],
        digest
    );
    let events: Vec<AppsEvent> = fixture
        .kept
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.event.clone())
        .collect();
    assert!(events
        .iter()
        .any(|event| matches!(event, AppsEvent::UpdateAsked { widened: false, .. })));
    assert!(events
        .iter()
        .any(|event| matches!(event, AppsEvent::Updated { .. })));
    assert_eq!(
        code_of(
            fixture
                .call(
                    "plugins.update",
                    json!({ "requestId": "u3", "package": package, "reviewedDigest": first["digest"] }),
                )
                .await
        ),
        "plugin_review_stale"
    );
}

#[test]
fn spec_plugin_005_an_update_is_admitted_as_plugins_manage() {
    assert_eq!(
        crate::product::method_list::action_for_method("plugins.update"),
        Some("plugins.manage")
    );
}
