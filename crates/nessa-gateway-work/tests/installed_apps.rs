use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth_ports::application::app_credential::{
    AppCredentialSnapshot, AppCredentials, AppRights,
};
use nessa_auth_ports::application::ports::{AccessError, CredentialEvidence, PortFuture};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::domain::{AudienceId, CredentialId};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::testing::{
    connected, person, KeptEnds, StandInConnection, StandInGate, StandInWire, Told,
};
use nessa_gateway_frame::{
    AdmittedAs, Connected, ConnectionId, ConnectionIds, LaneSizes, Lanes, OnConnection, Refusal,
    UntilItEnds, WayIn,
};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::installed_apps::{
    catalogue_fits, listing_fits, AppChats, CedarAppVersionPolicy, HeldTransfers,
    InstalledAppsArea, MayBeTrusted, SqliteAppStore, StartProjects, TrustedApps, TrustedAppsArea,
};
use nessa_installed_apps::application::{
    AppActivity, AppActor, AppConversations, AppCredentialAuthority, AppProjects, AppsAudit,
    AppsCaller, AppsRecord, AuditUnavailable, ConversationsUnavailable, CredentialRefusal,
    InstalledApps, IssuedAppCredential,
};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Default)]
struct Kept(Mutex<bool>);

impl AppsAudit for Kept {
    fn record(&self, _: &AppsRecord) -> Result<(), AuditUnavailable> {
        if *self.0.lock().unwrap() {
            return Err(AuditUnavailable);
        }
        Ok(())
    }
}

struct Credentials;

impl AppCredentials for Credentials {
    fn verify_app<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }

    fn read_app<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AppCredentialSnapshot> {
        Box::pin(async { Err(AccessError::Unavailable) })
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

impl AppCredentialAuthority for Credentials {
    fn issue<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        request: String,
        _: ExtensionAppId,
        rights: AppRights,
    ) -> PortFuture<'a, IssuedAppCredential, CredentialRefusal> {
        Box::pin(async move {
            if request == "used" {
                return Err(CredentialRefusal::Conflict);
            }
            Ok(IssuedAppCredential {
                credential_id: "credential".into(),
                secret: "secret".into(),
                expires_at: 7,
                rights: rights.iter().collect(),
            })
        })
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
    lost: Mutex<bool>,
    no_agent: Mutex<bool>,
    projects_fail: Mutex<bool>,
}

impl Chats {
    fn done(&self, many: u64) -> PortFuture<'_, u64, ConversationsUnavailable> {
        let lost = *self.lost.lock().unwrap();
        Box::pin(async move {
            if lost {
                Err(ConversationsUnavailable)
            } else {
                Ok(many)
            }
        })
    }
}

impl AppConversations for Chats {
    fn activity<'a>(
        &'a self,
        _: &'a AppActor,
    ) -> PortFuture<'a, AppActivity, ConversationsUnavailable> {
        Box::pin(async {
            Ok(AppActivity {
                conversations: 3,
                running: 2,
            })
        })
    }

    fn fence<'a>(&'a self, _: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async { Ok(()) })
    }

    fn unfence<'a>(&'a self, _: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable> {
        Box::pin(async { Ok(()) })
    }

    fn stop_all<'a>(&'a self, _: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        self.done(2)
    }

    fn erase_all<'a>(&'a self, _: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable> {
        self.done(3)
    }

    fn remove_project<'a>(
        &'a self,
        _: &'a AppsCaller,
        _: &'a AppActor,
        _: String,
        _: String,
    ) -> PortFuture<'a, u64, ConversationsUnavailable> {
        self.done(0)
    }
}

struct Projects(bool);

impl AppProjects for Projects {
    fn make_project<'a>(
        &'a self,
        _: &'a AppsCaller,
        _: &'a AppActor,
        _: String,
        name: String,
    ) -> PortFuture<'a, String, ConversationsUnavailable> {
        let fails = self.0;
        Box::pin(async move {
            if fails {
                return Err(ConversationsUnavailable);
            }
            Ok(format!("project-{name}"))
        })
    }
}

struct Starts(Arc<Chats>);

impl StartProjects for Starts {
    fn now(&self) -> Option<Box<dyn AppProjects>> {
        if *self.0.no_agent.lock().unwrap() {
            return None;
        }
        Some(Box::new(Projects(*self.0.projects_fail.lock().unwrap())))
    }
}

struct Gateway {
    _folder: tempfile::TempDir,
    way_in: WayIn<StandInWire>,
    transfers: HeldTransfers,
    connections: ConnectionIds,
    chats: Arc<Chats>,
    audit: Arc<Kept>,
}

struct Window {
    id: ConnectionId,
    _open: UntilItEnds,
}

fn gateway() -> Gateway {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let audit = Arc::new(Kept::default());
    let apps = Arc::new(
        InstalledApps::new(
            Box::new(SqliteAppStore::open(&root.join("apps.sqlite3")).unwrap()),
            audit.clone(),
            Arc::new(CedarAppVersionPolicy::new().unwrap()),
            listing_fits,
            catalogue_fits,
        )
        .with_credentials(Arc::new(Credentials)),
    );
    let chats = Arc::new(Chats::default());
    let transfers = HeldTransfers::new(Some(apps.clone()), Arc::default());
    let area = InstalledAppsArea {
        apps: Some(apps),
        chats: Some(AppChats {
            conversations: chats.clone(),
            projects: Arc::new(Starts(chats.clone())),
        }),
        transfers: transfers.clone(),
    };
    Gateway {
        _folder: folder,
        way_in: WayIn::new(area.routes(), StandInWire::default()),
        transfers,
        connections: ConnectionIds::default(),
        chats,
        audit,
    }
}

async fn asked(
    way_in: &WayIn<StandInWire>,
    connected: Connected,
    method: &str,
    params: Value,
) -> Told {
    let ends = Arc::new(KeptEnds::default());
    let request = way_in
        .request(method, "frame".into(), params, connected, ends)
        .expect("the area has the method");
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let admitted = way_in.admit(&lanes, request).expect("the lanes are free");
    let mut gate = StandInGate::default();
    gate.admits = Some(AdmittedAs::Owner);
    way_in.answer(admitted, &gate).await
}

impl Gateway {
    fn window(&self) -> Window {
        let connection = StandInConnection::with_room_for(1, &self.connections);
        let opened = connection.opened("owner", "org");
        Window {
            id: opened.id,
            _open: self.transfers.opened(opened),
        }
    }

    async fn told(&self, window: &Window, method: &str, params: Value) -> Told {
        let connected = Connected {
            connection: window.id,
            ..connected(person("owner", "org"))
        };
        asked(&self.way_in, connected, method, params).await
    }

    async fn call(&self, window: &Window, method: &str, params: Value) -> Value {
        match self.told(window, method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refused(
        &self,
        window: &Window,
        method: &str,
        params: Value,
    ) -> (&'static str, Happened) {
        match self.told(window, method, params).await {
            Told::Refusal(Refusal { code, happened, .. }) => (code, happened),
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }

    async fn send(&self, window: &Window, bytes: &[u8]) -> String {
        let begun = self
            .call(
                window,
                "plugins.beginTransfer",
                json!({"size": bytes.len(), "digest": hex::encode(Sha256::digest(bytes))}),
            )
            .await;
        let id = begun["transferId"].as_str().unwrap().to_owned();
        let parts: Vec<_> = bytes.chunks(32 * 1024).collect();
        for (at, part) in parts.iter().enumerate() {
            self.call(
                window,
                "plugins.writeTransfer",
                json!({
                    "transferId": id,
                    "offset": at * 32 * 1024,
                    "data": STANDARD.encode(part),
                    "last": at + 1 == parts.len(),
                }),
            )
            .await;
        }
        id
    }

    async fn installed(&self, window: &Window, app: &str, package: &Value) -> Value {
        let review = self
            .call(window, "plugins.review", json!({"package": package}))
            .await;
        self.call(
            window,
            "plugins.install",
            json!({
                "requestId": format!("install-{app}"),
                "package": package,
                "reviewedDigest": review["digest"],
            }),
        )
        .await
    }
}

fn package(app: &str, version: &str, asks: &[&str], page: &[u8]) -> Value {
    let manifest = json!({
        "schemaVersion": 1, "appId": app, "packageVersion": version,
        "entrypoint": "index.html", "source": "apps.example.com",
        "assets": [{
            "path": "index.html",
            "sizeBytes": page.len(),
            "sha256": hex::encode(Sha256::digest(page)),
        }],
        "requestedCapabilities": asks,
    });
    json!({
        "manifest": STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        "assets": [{"path": "index.html", "bytes": STANDARD.encode(page)}],
    })
}

fn notes() -> Value {
    package("notes", "1.0.0", &["sessions.change"], b"<p>notes</p>")
}

#[tokio::test]
async fn spec_workarea_031_an_app_is_reviewed_installed_changed_and_removed() {
    let gateway = gateway();
    let window = gateway.window();
    let installed = gateway.installed(&window, "notes", &notes()).await;
    assert_eq!(installed["plugin"]["pluginId"], "notes");
    assert_eq!(installed["plugin"]["setup"]["step"], "live");

    let listed = gateway.call(&window, "plugins.list", json!({})).await;
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
    assert_eq!(listed["items"][0]["sessions"], 3);
    assert_eq!(listed["items"][0]["running"], 2);

    let read = gateway
        .call(&window, "plugins.getPackage", json!({"pluginId": "notes"}))
        .await;
    assert_eq!(read["package"], notes());

    let held = gateway
        .call(
            &window,
            "plugins.getPermissions",
            json!({"pluginId": "notes"}),
        )
        .await;
    assert_eq!(
        held,
        json!({"requested": ["sessions.change"], "turnedOff": []})
    );
    let issued = gateway
        .call(
            &window,
            "plugins.issueCredential",
            json!({"requestId": "i", "pluginId": "notes"}),
        )
        .await;
    assert_eq!(issued["credential"], "secret");
    assert_eq!(issued["capabilities"], json!(["sessions.change"]));
    let stopped = gateway
        .call(
            &window,
            "plugins.stopSessions",
            json!({"requestId": "s", "pluginId": "notes"}),
        )
        .await;
    assert_eq!(stopped["stopped"], 2);
    let revoked = gateway
        .call(
            &window,
            "plugins.revokeCredentials",
            json!({"requestId": "r", "pluginId": "notes"}),
        )
        .await;
    assert_eq!(revoked["revoked"], 1);
    let off = gateway
        .call(
            &window,
            "plugins.setPermission",
            json!({
                "requestId": "p", "pluginId": "notes", "permission": "sessions.change", "on": false,
            }),
        )
        .await;
    assert_eq!(off["turnedOff"], json!(["sessions.change"]));
    let pinned = gateway
        .call(
            &window,
            "plugins.setPinned",
            json!({"requestId": "m", "pluginId": "notes", "sidebar": true}),
        )
        .await;
    assert_eq!(pinned["plugin"]["mountedSidebar"], true);

    let next = package("notes", "1.1.0", &["sessions.change"], b"<p>newer</p>");
    let update = |approval: Value| {
        let mut params = json!({"requestId": "u", "package": next});
        let extra = approval.as_object().unwrap().clone();
        params.as_object_mut().unwrap().extend(extra);
        params
    };
    let shown = gateway
        .call(&window, "plugins.update", update(json!({})))
        .await;
    assert!(shown.get("plugin").is_none());
    assert_eq!(shown["turnedOff"], json!(["sessions.change"]));
    let approved = update(json!({"reviewedDigest": shown["review"]["digest"]}));
    let updated = gateway.call(&window, "plugins.update", approved).await;
    assert_eq!(updated["plugin"]["packageVersion"], "1.1.0");

    let gone = gateway
        .call(
            &window,
            "plugins.uninstall",
            json!({"requestId": "g", "pluginId": "notes"}),
        )
        .await;
    assert_eq!(gone["pluginId"], "notes");
    let listed = gateway.call(&window, "plugins.list", json!({})).await;
    assert_eq!(listed, json!({"items": []}));
}

#[tokio::test]
async fn spec_workarea_031_a_team_approves_a_version_and_blocks_a_source() {
    let gateway = gateway();
    let window = gateway.window();
    let review = gateway
        .call(&window, "plugins.review", json!({"package": notes()}))
        .await;
    let approve = json!({
        "requestId": "a", "pluginId": "notes", "digest": review["digest"],
        "approved": true, "package": notes(),
    });
    let changed = gateway
        .call(&window, "plugins.setVersionApproved", approve)
        .await;
    assert_eq!(changed["changed"], true);
    let catalogue = gateway
        .call(&window, "plugins.listCatalog", json!({}))
        .await;
    let offered = |entries: &Value| {
        entries["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["pluginId"] == "notes")
    };
    assert!(offered(&catalogue));
    let asked_for = json!({"pluginId": "notes", "digest": review["digest"]});
    let read = gateway
        .call(&window, "plugins.getCatalogPackage", asked_for)
        .await;
    assert_eq!(read["package"], notes());

    gateway.installed(&window, "notes", &notes()).await;
    let block = json!({"requestId": "b", "source": "example.com", "blocked": true});
    let blocked = gateway
        .call(&window, "plugins.setSourceBlocked", block)
        .await;
    assert_eq!(blocked["ended"], json!(["notes"]));
    let again = json!({
        "requestId": "again", "package": notes(), "reviewedDigest": review["digest"],
    });
    assert_eq!(
        gateway.refused(&window, "plugins.install", again).await,
        ("plugin_blocked", Happened::No)
    );
    let other = json!({"requestId": "b", "source": "other.com", "blocked": true});
    assert_eq!(
        gateway
            .refused(&window, "plugins.setSourceBlocked", other)
            .await,
        ("request_reused", Happened::No)
    );
}

#[tokio::test]
async fn spec_workarea_032_what_one_window_sends_no_other_can_name() {
    let gateway = gateway();
    let (mine, other) = (gateway.window(), gateway.window());
    let transfer = gateway.send(&mine, notes().to_string().as_bytes()).await;
    let review = json!({"transfer": transfer});
    assert_eq!(
        gateway
            .refused(&other, "plugins.review", review.clone())
            .await,
        ("plugin_transfer_not_found", Happened::No)
    );
    let found = gateway.call(&mine, "plugins.review", review.clone()).await;
    assert_eq!(found["pluginId"], "notes");
    assert_eq!(
        gateway.refused(&mine, "plugins.review", review).await,
        ("plugin_transfer_not_found", Happened::No)
    );
}

#[tokio::test]
async fn spec_workarea_032_an_answer_past_one_frame_is_read_back_in_parts() {
    let gateway = gateway();
    let window = gateway.window();
    let page = vec![b'x'; 700 * 1024];
    let sent = gateway.send(&window, &page).await;
    let starter = json!({"pluginId": "big", "packageVersion": "1.0.0", "pageTransfer": sent});
    let made = gateway
        .call(&window, "plugins.createStarter", starter)
        .await;
    assert!(made.get("package").is_none());
    let (transfer, size) = (&made["transfer"]["transferId"], &made["transfer"]["size"]);
    let mut bytes = Vec::new();
    while (bytes.len() as u64) < size.as_u64().unwrap() {
        let part = json!({"transferId": transfer, "offset": bytes.len(), "maxBytes": 32 * 1024});
        let part = gateway.call(&window, "plugins.readTransfer", part).await;
        bytes.extend(STANDARD.decode(part["data"].as_str().unwrap()).unwrap());
    }
    assert_eq!(
        made["transfer"]["digest"],
        hex::encode(Sha256::digest(&bytes))
    );
    let package: Value = serde_json::from_slice(&bytes).unwrap();
    let kept = package["assets"].as_array().unwrap();
    assert!(kept
        .iter()
        .any(|asset| asset["bytes"] == STANDARD.encode(&page)));
    assert_eq!(
        gateway
            .refused(
                &window,
                "plugins.readTransfer",
                json!({"transferId": transfer, "offset": 0, "maxBytes": 1}),
            )
            .await,
        ("plugin_transfer_not_found", Happened::No)
    );
}

#[tokio::test]
async fn spec_workarea_032_what_a_window_sent_goes_with_it() {
    let gateway = gateway();
    for _ in 0..3 {
        let window = gateway.window();
        for _ in 0..4 {
            gateway.send(&window, b"{}").await;
        }
        let full = json!({"size": 2, "digest": "0".repeat(64)});
        assert_eq!(
            gateway
                .refused(&window, "plugins.beginTransfer", full)
                .await,
            ("plugin_transfer_limit_reached", Happened::No)
        );
    }
}

#[tokio::test]
async fn spec_workarea_033_a_refusal_says_whether_anything_happened() {
    let gateway = gateway();
    let window = gateway.window();
    let digest = gateway
        .call(&window, "plugins.review", json!({"package": notes()}))
        .await["digest"]
        .clone();
    let install = |request: &str, digest: &Value| json!({"requestId": request, "package": notes(), "reviewedDigest": digest});
    *gateway.chats.no_agent.lock().unwrap() = true;
    assert_eq!(
        gateway
            .refused(&window, "plugins.install", install("i", &digest))
            .await,
        ("unavailable", Happened::No)
    );
    *gateway.chats.no_agent.lock().unwrap() = false;
    let stale = json!("0".repeat(64));
    assert_eq!(
        gateway
            .refused(&window, "plugins.install", install("i", &stale))
            .await,
        ("plugin_review_stale", Happened::No)
    );
    *gateway.chats.projects_fail.lock().unwrap() = true;
    assert_eq!(
        gateway
            .refused(&window, "plugins.install", install("i", &digest))
            .await,
        ("unavailable", Happened::Unknown)
    );
    *gateway.chats.projects_fail.lock().unwrap() = false;
    gateway
        .call(&window, "plugins.install", install("i", &digest))
        .await;

    let notes = |request: &str| json!({"requestId": request, "pluginId": "notes"});
    let absent = json!({"requestId": "r", "pluginId": "absent"});
    for method in [
        "plugins.uninstall",
        "plugins.stopSessions",
        "plugins.issueCredential",
    ] {
        assert_eq!(
            gateway.refused(&window, method, absent.clone()).await,
            ("plugin_not_installed", Happened::No),
            "{method}"
        );
    }
    assert_eq!(
        gateway
            .refused(&window, "plugins.issueCredential", notes("used"))
            .await,
        ("plugin_credential_conflict", Happened::Unknown)
    );
    *gateway.chats.lost.lock().unwrap() = true;
    for method in [
        "plugins.uninstall",
        "plugins.stopSessions",
        "plugins.revokeCredentials",
    ] {
        assert_eq!(
            gateway.refused(&window, method, notes("lost")).await,
            ("unavailable", Happened::Unknown),
            "{method}"
        );
    }
    let block = json!({"requestId": "b", "source": "example.com", "blocked": true});
    assert_eq!(
        gateway
            .refused(&window, "plugins.setSourceBlocked", block)
            .await,
        ("unavailable", Happened::Unknown)
    );
    *gateway.audit.0.lock().unwrap() = true;
    assert_eq!(
        gateway
            .refused(&window, "plugins.revokeCredentials", notes("unrecorded"))
            .await
            .1,
        Happened::Unknown
    );
}

#[tokio::test]
async fn spec_workarea_033_what_is_not_well_formed_is_refused_before_anything() {
    let gateway = gateway();
    let window = gateway.window();
    let digest = "a".repeat(64);
    for (method, params) in [
        ("plugins.list", json!({"app": "x"})),
        ("plugins.getPackage", json!({"pluginId": "No Such"})),
        ("plugins.review", json!({})),
        (
            "plugins.review",
            json!({"package": notes(), "transfer": "0".repeat(36)}),
        ),
        (
            "plugins.createStarter",
            json!({"pluginId": "a", "packageVersion": "1", "server": "node", "page": "eA=="}),
        ),
        (
            "plugins.stopSessions",
            json!({"requestId": "", "pluginId": "notes"}),
        ),
        (
            "plugins.revokeCredentials",
            json!({"requestId": "r".repeat(129), "pluginId": "notes"}),
        ),
        (
            "plugins.uninstall",
            json!({"requestId": "r".repeat(257), "pluginId": "notes"}),
        ),
        (
            "plugins.update",
            json!({"requestId": "u", "package": notes(), "turnedOff": []}),
        ),
        (
            "plugins.setVersionApproved",
            json!({"requestId": "a", "pluginId": "notes", "digest": digest, "approved": true}),
        ),
        (
            "plugins.setVersionApproved",
            json!({
                "requestId": "a", "pluginId": "notes", "digest": digest, "approved": false,
                "package": notes(),
            }),
        ),
        (
            "plugins.getCatalogPackage",
            json!({"pluginId": "notes", "digest": "A".repeat(64)}),
        ),
        (
            "plugins.setSourceBlocked",
            json!({"requestId": "b", "source": "not a domain", "blocked": true}),
        ),
        (
            "plugins.beginTransfer",
            json!({"size": 0, "digest": digest}),
        ),
    ] {
        assert_eq!(
            gateway.refused(&window, method, params.clone()).await,
            ("invalid_request", Happened::No),
            "{method} {params}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_033_a_gateway_that_keeps_no_apps_says_so() {
    let area = InstalledAppsArea {
        apps: None,
        chats: None,
        transfers: HeldTransfers::new(None, Arc::default()),
    };
    let way_in = WayIn::new(area.routes(), StandInWire::default());
    for (method, params) in [
        ("plugins.list", json!({})),
        ("plugins.listCatalog", json!({})),
        ("plugins.getPackage", json!({"pluginId": "notes"})),
        (
            "plugins.stopSessions",
            json!({"requestId": "s", "pluginId": "notes"}),
        ),
        (
            "plugins.beginTransfer",
            json!({"size": 1, "digest": "a".repeat(64)}),
        ),
    ] {
        let told = asked(&way_in, connected(person("owner", "org")), method, params).await;
        let Told::Refusal(refusal) = told else {
            panic!("{method} was answered");
        };
        assert_eq!(refusal.code, "not_supported", "{method}");
        assert_eq!(refusal.happened, Happened::No, "{method}");
    }
}

#[derive(Default)]
struct Trusts {
    servers: Mutex<Vec<String>>,
    asked: Mutex<Vec<(String, String)>>,
    lost: bool,
}

#[async_trait]
impl TrustedApps for Trusts {
    fn trusted(&self) -> Vec<String> {
        self.servers.lock().unwrap().clone()
    }

    async fn untrust(&self, by: ConversationCaller, server: &str) -> Result<bool, MayBeTrusted> {
        if self.lost {
            return Err(MayBeTrusted);
        }
        let by = (by.principal_id.as_str().to_owned(), by.action_id);
        self.asked.lock().unwrap().push(by);
        let mut servers = self.servers.lock().unwrap();
        let before = servers.len();
        servers.retain(|held| held != server);
        Ok(servers.len() < before)
    }
}

async fn on_trust(trusted: Option<Arc<Trusts>>, method: &str, params: Value) -> Told {
    let trusted = trusted.map(|trusts| trusts as Arc<dyn TrustedApps>);
    let way_in = WayIn::new(TrustedAppsArea { trusted }.routes(), StandInWire::default());
    asked(&way_in, connected(person("owner", "org")), method, params).await
}

fn untrust(server: &str) -> Value {
    json!({"requestId": "u", "server": server})
}

#[tokio::test]
async fn spec_workarea_034_an_always_allowed_app_is_listed_until_it_is_taken_back() {
    let trusts = Arc::new(Trusts {
        servers: Mutex::new(vec!["figma".into()]),
        ..Trusts::default()
    });
    let ask = |method: &'static str, params: Value| on_trust(Some(trusts.clone()), method, params);
    assert_eq!(
        ask("plugins.listTrusted", json!({})).await,
        Told::Answer(json!({"items": ["figma"]}))
    );
    for applied in [true, false] {
        assert_eq!(
            ask("plugins.revokeTrust", untrust("figma")).await,
            Told::Answer(json!({"requestId": "u", "applied": applied}))
        );
    }
    assert_eq!(
        *trusts.asked.lock().unwrap(),
        vec![("owner".to_owned(), "u".to_owned()); 2]
    );
}

#[tokio::test]
async fn spec_workarea_034_an_untrust_that_did_not_answer_may_have_happened() {
    let lost = Arc::new(Trusts {
        lost: true,
        ..Trusts::default()
    });
    for (trusts, params, code, happened) in [
        (
            Some(lost),
            untrust("figma"),
            "unavailable",
            Happened::Unknown,
        ),
        (None, untrust("figma"), "not_supported", Happened::No),
        (
            Some(Arc::default()),
            untrust(""),
            "invalid_request",
            Happened::No,
        ),
    ] {
        let Told::Refusal(refusal) = on_trust(trusts, "plugins.revokeTrust", params).await else {
            panic!("{code} expected");
        };
        assert_eq!((refusal.code, refusal.happened), (code, happened));
    }
}
