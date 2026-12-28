use super::*;
use nessa_gateway_frame::testing::StandInConnection;
use nessa_gateway_frame::{ConnectionIds, OnConnection, OnConnections, UntilItEnds};
use nessa_gateway_work::installed_apps::{
    catalogue_fits, listing_fits, AppChats, CedarAppVersionPolicy, HeldTransfers,
    InstalledAppsArea, ProjectDefaults, ServiceAppConversations, ServiceProjects,
    ServiceTrustedApps, SqliteAppStore, StartsWith, TrustedApps, TrustedAppsArea,
};
use nessa_installed_apps::application::{
    AppStore, AppsAudit, AppsRecord, AuditUnavailable, InstalledApps,
};

#[derive(Default)]
struct Kept(Mutex<Vec<AppsRecord>>, std::sync::atomic::AtomicBool);

impl AppsAudit for Kept {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

fn apps() -> (tempfile::TempDir, Arc<InstalledApps>, Arc<Kept>) {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let store = SqliteAppStore::open(&root.join("apps.sqlite3")).unwrap();
    let kept = Arc::new(Kept::default());
    (
        folder,
        Arc::new(InstalledApps::new(
            Box::new(store),
            kept.clone(),
            Arc::new(CedarAppVersionPolicy::new().unwrap()),
            listing_fits,
            catalogue_fits,
        )),
        kept,
    )
}

fn with(id: &str, method: &str, params: Value) -> RequestFrame {
    let mut frame = request(id, method);
    frame.params = params;
    frame
}

fn payload(message: OutgoingMessage) -> Value {
    let OutgoingMessage::Response(response) = message else {
        panic!("response expected");
    };
    assert!(response.ok, "{:?}", response.error);
    response.payload.unwrap()
}

struct NoAgent;

impl ProjectDefaults for NoAgent {
    fn now(&self) -> Option<StartsWith> {
        None
    }
}

pub(super) fn with_apps_area(state: ProductRouteState) -> ProductRouteState {
    let transfers = HeldTransfers::new(
        state.accounts.apps.clone(),
        state.accounts.held_transfers.clone(),
    );
    let service = state.conversation.service.clone();
    let apps = InstalledAppsArea {
        apps: state.accounts.apps.clone(),
        chats: service.clone().map(|service| AppChats {
            conversations: Arc::new(ServiceAppConversations(service.clone())),
            projects: Arc::new(ServiceProjects {
                service,
                defaults: Arc::new(NoAgent),
            }),
        }),
        transfers: transfers.clone(),
    };
    let trusted = TrustedAppsArea {
        trusted: service
            .map(|service| Arc::new(ServiceTrustedApps(service)) as Arc<dyn TrustedApps>),
    };
    let state = state
        .with_areas(apps.routes().join(trusted.routes()))
        .with_connection_work(OnConnections::default().and("work", Arc::new(transfers)));
    crate::product::library_door::tests::with_work_follows(state, None)
}

struct Window {
    without_apps: ProductRouteState,
    state: ProductRouteState,
    ids: Arc<ConnectionIds>,
    id: ConnectionId,
    _open: UntilItEnds,
}

impl Window {
    fn on(without_apps: ProductRouteState, ids: Arc<ConnectionIds>) -> Self {
        let state = with_apps_area(without_apps.clone());
        let opened = StandInConnection::with_room_for(1, &ids).opened("owner", "organization");
        let transfers = HeldTransfers::new(
            state.accounts.apps.clone(),
            state.accounts.held_transfers.clone(),
        );
        Self {
            without_apps,
            state,
            ids,
            id: opened.id,
            _open: transfers.opened(opened),
        }
    }

    fn another(&self) -> Self {
        Self::on(self.without_apps.clone(), self.ids.clone())
    }
}

fn connected(state: ProductRouteState) -> Window {
    Window::on(state, Arc::default())
}

async fn dispatch(
    window: &Window,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    dispatch_on(
        &window.state,
        session,
        Admitted::unmetered(Request::decode(frame)),
        Places {
            connection: Some(window.id),
            ..Places::default()
        },
    )
    .await
}

async fn owner(
    grants: &[&str],
    role: MembershipRole,
) -> (Window, AuthenticatedSession, Arc<Kept>, tempfile::TempDir) {
    let (folder, apps, kept) = apps();
    let (state, authority) = fixture(role);
    *authority.snapshot.lock().unwrap() = snapshot_with(role, MembershipStatus::Active, grants);
    let state = connected(state.with_apps(apps));
    let session = authenticate(&state.state).await;
    (state, session, kept, folder)
}

#[test]
fn every_apps_method_but_the_transfer_read_is_admitted_as_plugins_manage() {
    for method in [
        "plugins.createStarter",
        "plugins.review",
        "plugins.install",
        "plugins.list",
        "plugins.getPackage",
        "plugins.setPinned",
        "plugins.uninstall",
        "plugins.listTrusted",
        "plugins.revokeTrust",
        "plugins.beginTransfer",
        "plugins.writeTransfer",
    ] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
    assert_eq!(
        crate::product::method_list::action_for_method("plugins.readTransfer"),
        Some("plugins.read")
    );
}

#[tokio::test]
async fn apps_set_mounted_validates_request_id_and_round_trips_mount_state() {
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "1",
                    "plugins.setPinned",
                    json!({ "requestId": "", "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "invalid_request"
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "2",
                    "plugins.setPinned",
                    json!({ "requestId": "x".repeat(257), "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "invalid_request"
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "3",
                    "plugins.setPinned",
                    json!({ "requestId": "m1", "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "plugin_not_installed"
    );
    let started = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let _ = payload(
        dispatch(
            &state,
            &session,
            with(
                "5",
                "plugins.install",
                json!({
                    "requestId": "i1",
                    "package": started["package"],
                    "reviewedDigest": started["review"]["digest"]
                }),
            ),
        )
        .await,
    );
    let pinned = payload(
        dispatch(
            &state,
            &session,
            with(
                "6",
                "plugins.setPinned",
                json!({ "requestId": "m2", "pluginId": "notes", "sidebar": true }),
            ),
        )
        .await,
    );
    assert_eq!(pinned["plugin"]["mountedSidebar"], json!(true));
    let listed = payload(dispatch(&state, &session, request("7", "plugins.list")).await);
    assert_eq!(listed["items"][0]["mountedSidebar"], json!(true));
    let unpinned = payload(
        dispatch(
            &state,
            &session,
            with(
                "8",
                "plugins.setPinned",
                json!({ "requestId": "m3", "pluginId": "notes", "sidebar": false }),
            ),
        )
        .await,
    );
    assert!(unpinned["plugin"].get("mountedSidebar").is_none());
}

#[tokio::test]
async fn without_a_store_every_method_says_it_is_not_configured() {
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::MANAGE,
    );
    let session = authenticate(&state).await;
    let state = connected(state);
    assert_eq!(
        code_of(dispatch(&state, &session, request("1", "plugins.list")).await),
        "not_supported"
    );
}

#[tokio::test]
async fn a_caller_without_plugins_manage_installs_nothing() {
    let (state, session, kept, _folder) =
        owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
    let starter = with(
        "1",
        "plugins.createStarter",
        json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, starter).await),
        "not_allowed"
    );
    let install = with(
        "2",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": { "manifest": "e30=", "assets": [] },
            "reviewedDigest": "a".repeat(64),
        }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, install).await),
        "not_allowed"
    );
    assert!(kept.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_dynamic_starter_names_its_server_and_what_it_asks_for() {
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0", "server": "bun" }),
            ),
        )
        .await,
    );
    assert_eq!(
        made["review"]["server"],
        json!({ "entry": "server/main.mjs", "runtime": "bun" })
    );
    assert_eq!(
        made["review"]["requestedCapabilities"],
        json!(["sessions.change"])
    );
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": made["package"] })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);
    let plain = payload(
        dispatch(
            &state,
            &session,
            with(
                "3",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    assert!(plain["review"].get("server").is_none());
    let unknown = with(
        "4",
        "plugins.createStarter",
        json!({ "pluginId": "notes", "packageVersion": "1.0.0", "server": "deno" }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, unknown).await),
        "invalid_request"
    );
}

#[tokio::test]
async fn the_owner_installs_the_reviewed_package_reads_it_back_and_removes_it() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let package = made["package"].clone();
    let digest = made["review"]["digest"].as_str().unwrap().to_owned();
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": package })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);

    let stale = with(
        "3",
        "plugins.install",
        json!({ "requestId": "r0", "package": package, "reviewedDigest": "0".repeat(64) }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, stale).await),
        "plugin_review_stale"
    );
    assert!(kept.0.lock().unwrap().is_empty());

    let installed = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.install",
                json!({ "requestId": "r1", "package": package, "reviewedDigest": digest }),
            ),
        )
        .await,
    );
    assert_eq!(
        installed,
        json!({ "requestId": "r1", "plugin": {
            "pluginId": "notes",
            "packageVersion": "1.0.0",
            "digest": digest,
            "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
            "commands": [],
            "setup": { "step": "live", "trust": "local" },
        } })
    );
    assert_eq!(
        payload(dispatch(&state, &session, request("5", "plugins.list")).await),
        json!({ "items": [{
            "pluginId": "notes",
            "packageVersion": "1.0.0",
            "digest": digest,
            "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
            "commands": [],
            "sessions": 0,
            "running": 0,
            "setup": { "step": "live", "trust": "local" },
        }] })
    );
    let read = payload(
        dispatch(
            &state,
            &session,
            with("6", "plugins.getPackage", json!({ "pluginId": "notes" })),
        )
        .await,
    );
    assert_eq!(
        read["package"], package,
        "the bytes read are the bytes reviewed"
    );
    assert_eq!(read["review"]["digest"], digest.as_str());

    let removed = payload(
        dispatch(
            &state,
            &session,
            with(
                "7",
                "plugins.uninstall",
                json!({ "requestId": "u1", "pluginId": "notes" }),
            ),
        )
        .await,
    );
    assert_eq!(removed, json!({ "requestId": "u1", "pluginId": "notes" }));
    assert_eq!(
        payload(dispatch(&state, &session, request("8", "plugins.list")).await),
        json!({ "items": [] })
    );
    assert_eq!(kept.0.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn spec_plugcmd_001_commands_are_listed_once_setup_has_finished() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use nessa_apps_core::setup::SetupStep;
    use nessa_types::app_identity::ExtensionAppId;

    let (state, session, _kept, folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let mut package = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    )["package"]
        .take();
    let mut manifest: Value = serde_json::from_slice(
        &STANDARD
            .decode(package["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    let commands = json!([
        { "id": "side-chat", "title": "Start side chat", "on": ["session"], "view": "main" },
        { "id": "quiz", "title": "Quiz me", "on": ["session"], "view": "main" },
    ]);
    manifest["commands"] = commands.clone();
    package["manifest"] = json!(STANDARD.encode(serde_json::to_vec(&manifest).unwrap()));
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": package })),
        )
        .await,
    );
    let install = with(
        "3",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": package,
            "reviewedDigest": reviewed["digest"],
        }),
    );
    let installed = payload(dispatch(&state, &session, install).await);
    assert_eq!(installed["plugin"]["commands"], commands);

    let app = ExtensionAppId::new("notes").unwrap();
    let mut store = SqliteAppStore::open(&folder.path().join("private/apps.sqlite3")).unwrap();
    let install_id = store.setup(&app).unwrap().unwrap().install_id;
    let (conversations, _, _, _) = crate::conversation_test_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let state = connected(
        state
            .without_apps
            .with_conversations(Arc::new(conversations)),
    );
    for (step, listed) in [(SetupStep::Project, json!([])), (SetupStep::Live, commands)] {
        store.record_step(&app, &install_id, step, None).unwrap();
        let answer = payload(dispatch(&state, &session, request("4", "plugins.list")).await);
        assert_eq!(answer["items"][0]["commands"], listed, "{answer}");
    }
}

#[tokio::test]
async fn spec_plugin_013_an_unfinished_setup_is_listed_at_its_recorded_step() {
    use crate::conversation::application::ConversationLimits;
    use nessa_apps_core::setup::SetupStep;
    use nessa_types::app_identity::ExtensionAppId;

    let (state, session, _kept, folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let install = with(
        "2",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": made["package"],
            "reviewedDigest": made["review"]["digest"],
        }),
    );
    payload(dispatch(&state, &session, install).await);
    let mounted = with(
        "3",
        "plugins.setPinned",
        json!({ "requestId": "m1", "pluginId": "notes", "sidebar": true }),
    );
    payload(dispatch(&state, &session, mounted).await);

    let (conversations, _, _, _) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    let state = connected(
        state
            .without_apps
            .with_conversations(Arc::new(conversations)),
    );
    let app = ExtensionAppId::new("notes").unwrap();
    let mut store = SqliteAppStore::open(&folder.path().join("private/apps.sqlite3")).unwrap();
    let install_id = store.setup(&app).unwrap().unwrap().install_id;
    for (step, project, listed, sidebar) in [
        (SetupStep::Row, None, "row", Value::Null),
        (
            SetupStep::Project,
            Some("project-1"),
            "project",
            Value::Null,
        ),
        (SetupStep::Live, None, "live", json!(true)),
    ] {
        store
            .record_step(&app, &install_id, step, project.map(str::to_owned))
            .unwrap();
        let answer =
            payload(dispatch(&state, &session, with("4", "plugins.list", json!({}))).await);
        let entry = &answer["items"][0];
        assert_eq!(entry["setup"]["step"], listed, "{answer}");
        assert_eq!(entry["mountedSidebar"], sidebar, "{answer}");
        let offered = entry["views"].as_array().unwrap().len();
        assert_eq!(offered, usize::from(step == SetupStep::Live), "{answer}");
    }
}

#[test]
fn spec_apppane_001_the_schema_carries_the_bounds_a_view_is_checked_against() {
    use nessa_types::app_identity::{AppViewId, MAX_APP_VIEW_ID_BYTES};
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/product/v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let view = &schema["$defs"]["PluginView"]["properties"];
    let shown = &schema["$defs"]["WorkspacePluginView"]["properties"]["view"];
    assert_eq!(
        view["title"]["maxLength"],
        nessa_app_package::MAX_VIEW_TITLE_CHARS
    );
    for id in [&view["id"], shown] {
        assert_eq!(id["maxLength"], MAX_APP_VIEW_ID_BYTES, "{id}");
        assert_eq!(id["pattern"], "^[a-z0-9][a-z0-9_-]*$", "{id}");
    }
    for (id, parses) in [
        ("a", true),
        ("0-_", true),
        ("-a", false),
        ("A", false),
        ("a.b", false),
    ] {
        assert_eq!(AppViewId::new(id).is_ok(), parses, "{id}");
    }
}

#[test]
fn spec_plugcmd_001_the_schema_carries_the_bounds_a_command_is_checked_against() {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/product/v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let view = &schema["$defs"]["PluginView"]["properties"];
    let command = &schema["$defs"]["PluginCommand"]["properties"];
    for (checked, against) in [("id", "id"), ("view", "id"), ("title", "title")] {
        for bound in ["maxLength", "pattern"] {
            assert_eq!(command[checked][bound], view[against][bound], "{checked}");
        }
    }
}

#[test]
fn spec_lent_001_the_schema_carries_the_bounds_a_tool_is_checked_against() {
    use nessa_app_package::{
        MAX_TOOLS, MAX_TOOL_DESCRIPTION_CHARS, MAX_TOOL_NAME_BYTES, MAX_VIEWS,
    };
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/product/v1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let tool = &schema["$defs"]["PluginTool"]["properties"];
    let tools = &schema["$defs"]["PluginReview"]["properties"]["tools"];
    assert_eq!(tool["name"]["maxLength"], MAX_TOOL_NAME_BYTES);
    assert_eq!(tool["description"]["maxLength"], MAX_TOOL_DESCRIPTION_CHARS);
    assert_eq!(tools["maxItems"], MAX_TOOLS * MAX_VIEWS);
}

async fn sent(state: &Window, session: &AuthenticatedSession, bytes: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use sha2::{Digest, Sha256};
    let begun = payload(
        dispatch(
            state,
            session,
            with(
                "b",
                "plugins.beginTransfer",
                json!({ "size": bytes.len(), "digest": hex::encode(Sha256::digest(bytes)) }),
            ),
        )
        .await,
    );
    let id = begun["transferId"].as_str().unwrap().to_owned();
    let mut offset = 0;
    for part in bytes.chunks(32 * 1024) {
        let last = offset + part.len() == bytes.len();
        let written = payload(
            dispatch(
                state,
                session,
                with(
                    "w",
                    "plugins.writeTransfer",
                    json!({ "transferId": id, "offset": offset, "data": STANDARD.encode(part), "last": last }),
                ),
            )
            .await,
        );
        offset += part.len();
        assert_eq!(written, json!({ "received": offset, "complete": last }));
    }
    id
}

async fn read_back(state: &Window, session: &AuthenticatedSession, transfer: &Value) -> Value {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use sha2::{Digest, Sha256};
    let id = transfer["transferId"].as_str().unwrap();
    let size = transfer["size"].as_u64().unwrap() as usize;
    let mut bytes = Vec::new();
    while bytes.len() < size {
        let part = payload(
            dispatch(
                state,
                session,
                with(
                    "r",
                    "plugins.readTransfer",
                    json!({ "transferId": id, "offset": bytes.len(), "maxBytes": 32 * 1024 }),
                ),
            )
            .await,
        );
        let data = STANDARD.decode(part["data"].as_str().unwrap()).unwrap();
        assert!(!data.is_empty());
        bytes.extend(data);
    }
    assert_eq!(transfer["size"], bytes.len());
    assert_eq!(transfer["digest"], hex::encode(Sha256::digest(&bytes)));
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn a_page_past_one_frame_goes_in_parts_and_installs_only_as_reviewed() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::owner(), MembershipRole::Admin).await;
    let page = format!(
        "<!doctype html><title>Big</title>{}",
        "x".repeat(300 * 1024)
    );
    let page_transfer = sent(&state, &session, page.as_bytes()).await;
    let another_connection = state.another();
    assert_eq!(
        code_of(
            dispatch(
                &another_connection,
                &session,
                with(
                    "0",
                    "plugins.createStarter",
                    json!({ "pluginId": "big", "packageVersion": "1.0.0", "pageTransfer": page_transfer }),
                ),
            )
            .await
        ),
        "plugin_transfer_not_found",
        "another connection of the same owner cannot name it",
    );
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "big", "packageVersion": "1.0.0", "pageTransfer": page_transfer }),
            ),
        )
        .await,
    );
    assert!(made.get("package").is_none(), "too large to answer inline");
    let package = read_back(&state, &session, &made["transfer"]).await;
    let digest = made["review"]["digest"].as_str().unwrap().to_owned();

    let mut swapped = package.clone();
    for asset in swapped["assets"].as_array_mut().unwrap() {
        if asset["path"] == "index.html" {
            let mut bytes = STANDARD.decode(asset["bytes"].as_str().unwrap()).unwrap();
            bytes[40] = b'y';
            asset["bytes"] = json!(STANDARD.encode(bytes));
        }
    }
    let swapped = sent(&state, &session, &serde_json::to_vec(&swapped).unwrap()).await;
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "2",
                    "plugins.install",
                    json!({ "requestId": "r0", "transfer": swapped, "reviewedDigest": digest }),
                ),
            )
            .await
        ),
        "plugin_package_invalid"
    );

    let whole = sent(&state, &session, &serde_json::to_vec(&package).unwrap()).await;
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("3", "plugins.review", json!({ "transfer": whole })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("3b", "plugins.review", json!({ "transfer": whole })),
            )
            .await
        ),
        "plugin_transfer_not_found",
        "its one use ended it"
    );
    let whole = sent(&state, &session, &serde_json::to_vec(&package).unwrap()).await;
    let installed = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.install",
                json!({ "requestId": "r1", "transfer": whole, "reviewedDigest": digest }),
            ),
        )
        .await,
    );
    assert_eq!(installed["plugin"]["pluginId"], "big");
    let read = payload(
        dispatch(
            &state,
            &session,
            with("5", "plugins.getPackage", json!({ "pluginId": "big" })),
        )
        .await,
    );
    assert_eq!(
        read_back(&state, &session, &read["transfer"]).await,
        package
    );

    for params in [
        json!({ "requestId": "r2", "reviewedDigest": digest }),
        json!({ "requestId": "r2", "transfer": whole, "package": package, "reviewedDigest": digest }),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with("6", "plugins.install", params)).await),
            "invalid_request"
        );
    }
    let unknown = "00000000-0000-4000-8000-000000000000";
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("7", "plugins.review", json!({ "transfer": unknown })),
            )
            .await
        ),
        "plugin_transfer_not_found"
    );
}

#[tokio::test]
async fn shapes_are_checked_before_anything_is_kept() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.createStarter",
            json!({ "pluginId": "nessa", "packageVersion": "1" }),
        ),
        ("2", "plugins.createStarter", json!({ "pluginId": "notes" })),
        ("3", "plugins.getPackage", json!({ "pluginId": "Not An Id" })),
        ("4", "plugins.uninstall", json!({ "pluginId": "notes" })),
        ("5", "plugins.list", json!({ "extra": true })),
        (
            "6",
            "plugins.install",
            json!({ "requestId": "r", "package": { "manifest": "!!", "assets": [] }, "reviewedDigest": "a".repeat(64) }),
        ),
    ] {
        let code = code_of(dispatch(&state, &session, with(id, method, params)).await);
        assert!(
            ["invalid_request", "plugin_package_invalid"].contains(&code.as_str()),
            "{method}: {code}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

#[test]
fn spec_plugin_006_approving_and_blocking_are_admitted_as_plugins_manage() {
    for method in ["plugins.setVersionApproved", "plugins.setSourceBlocked"] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_006_a_member_neither_approves_nor_blocks() {
    let (state, session, kept, _folder) =
        owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "a".repeat(64), "approved": true }),
        ),
        (
            "2",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "example.com", "blocked": true }),
        ),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with(id, method, params)).await),
            "not_allowed",
            "{method}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_plugin_006_an_approval_or_block_that_names_nothing_valid_is_refused() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "A".repeat(64), "approved": true }),
        ),
        (
            "2",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "a".repeat(63), "approved": true }),
        ),
        (
            "3",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "example", "blocked": true }),
        ),
        (
            "4",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "https://example.com", "blocked": true }),
        ),
        (
            "5",
            "plugins.setSourceBlocked",
            json!({ "requestId": "", "source": "example.com", "blocked": true }),
        ),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with(id, method, params)).await),
            "invalid_request",
            "{method}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

mod credentials {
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
}

mod catalogue {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use nessa_apps_core::shipped::{
        MAX_SHIPPED_DESCRIPTION_BYTES, MAX_SHIPPED_NAME_BYTES, MAX_SHIPPED_VERSIONS, SHIPPED,
    };
    use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

    async fn admin() -> (Window, AuthenticatedSession, Arc<Kept>, tempfile::TempDir) {
        owner(&nessa_types::permissions::owner(), MembershipRole::Admin).await
    }

    async fn call(
        state: &Window,
        session: &AuthenticatedSession,
        method: &str,
        params: Value,
    ) -> OutgoingMessage {
        dispatch(state, session, with("1", method, params)).await
    }

    async fn shaped(
        state: &Window,
        session: &AuthenticatedSession,
        app: &str,
        version: &str,
        shape: impl FnOnce(&mut Value),
    ) -> (Value, String) {
        let made = payload(
            call(
                state,
                session,
                "plugins.createStarter",
                json!({ "pluginId": app, "packageVersion": version }),
            )
            .await,
        );
        let mut manifest: Value = serde_json::from_slice(
            &STANDARD
                .decode(made["package"]["manifest"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        manifest["source"] = json!("apps.example.org");
        shape(&mut manifest);
        let mut package = made["package"].clone();
        package["manifest"] = json!(STANDARD.encode(serde_json::to_vec(&manifest).unwrap()));
        let review = payload(
            call(
                state,
                session,
                "plugins.review",
                json!({ "package": package }),
            )
            .await,
        );
        (package, review["digest"].as_str().unwrap().to_owned())
    }

    async fn catalogue(state: &Window, session: &AuthenticatedSession) -> Vec<Value> {
        payload(call(state, session, "plugins.listCatalog", json!({})).await)["items"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn listed(entries: &[Value]) -> Vec<(String, String)> {
        entries
            .iter()
            .map(|entry| {
                (
                    entry["pluginId"].as_str().unwrap().to_owned(),
                    entry["trust"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    fn with_shipped(team: &[&str]) -> Vec<(String, String)> {
        ["experiments", "side-chat", "student-workspace", "workflows"]
            .iter()
            .map(|app| ((*app).to_owned(), "nessa".to_owned()))
            .chain(
                team.iter()
                    .map(|app| ((*app).to_owned(), "team".to_owned())),
            )
            .collect()
    }

    #[test]
    fn spec_plugin_018_the_catalogue_and_its_read_are_admitted_as_plugins_manage() {
        for method in ["plugins.listCatalog", "plugins.getCatalogPackage"] {
            assert_eq!(
                crate::product::method_list::action_for_method(method),
                Some("plugins.manage"),
                "{method}"
            );
        }
    }

    #[tokio::test]
    async fn spec_plugin_018_a_session_without_plugins_manage_reads_no_catalogue() {
        let (state, session, _kept, _folder) =
            owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
        for (method, params) in [
            ("plugins.listCatalog", json!({})),
            (
                "plugins.getCatalogPackage",
                json!({ "pluginId": SHIPPED[0].app, "digest": SHIPPED[0].digest }),
            ),
        ] {
            assert_eq!(
                code_of(call(&state, &session, method, params).await),
                "not_allowed",
                "{method}"
            );
        }
    }

    #[tokio::test]
    async fn spec_plugin_018_shipped_is_made_by_nessa() {
        let (state, session, _kept, _folder) = admin().await;
        let entries = catalogue(&state, &session).await;
        assert_eq!(listed(&entries), with_shipped(&[]));
        let shipped = &entries[2];
        assert_eq!(shipped["name"], json!(SHIPPED[0].name));
        assert_eq!(shipped["description"], json!(SHIPPED[0].description));
        assert_eq!(shipped["digest"], json!(SHIPPED[0].digest));
        assert_eq!(
            shipped["requestedCapabilities"],
            json!(["sessions.change", "issues.change", "artifacts.change"])
        );
        assert_eq!(shipped["desktop"], json!([]));
        let read = payload(
            call(
                &state,
                &session,
                "plugins.getCatalogPackage",
                json!({ "pluginId": SHIPPED[0].app, "digest": SHIPPED[0].digest }),
            )
            .await,
        );
        assert_eq!(read["review"]["trust"], json!("nessa"));
        assert_eq!(read["review"]["digest"], json!(SHIPPED[0].digest));
        assert!(
            read.get("package").is_none(),
            "a page past one frame is a transfer"
        );
        let package = read_back(&state, &session, &read["transfer"]).await;
        let reviewed = payload(
            call(
                &state,
                &session,
                "plugins.review",
                json!({ "package": package }),
            )
            .await,
        );
        assert_eq!(reviewed["trust"], json!("nessa"));
        assert_eq!(reviewed["digest"], json!(SHIPPED[0].digest));
    }

    #[tokio::test]
    async fn spec_plugin_018_approval_keeps_bytes_and_the_catalogue_offers_them() {
        let (state, session, kept, _folder) = admin().await;
        let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
        assert_eq!(
            payload(
                call(
                    &state,
                    &session,
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package }),
                )
                .await
            ),
            json!({ "requestId": "a1", "changed": true })
        );
        let (next, next_digest) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
        let transfer = sent(&state, &session, &serde_json::to_vec(&next).unwrap()).await;
        assert_eq!(
            payload(
                call(
                    &state,
                    &session,
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a2", "pluginId": "notes", "digest": next_digest, "approved": true, "transfer": transfer }),
                )
                .await
            ),
            json!({ "requestId": "a2", "changed": true })
        );
        let entries = catalogue(&state, &session).await;
        let shipped = |index: usize| {
            nessa_app_package::shipped_package(&SHIPPED[index])
                .unwrap()
                .manifest()
                .package_version()
                .to_string()
        };
        let (workspace, experiments, side_chat) = (shipped(0), shipped(1), shipped(2));
        let workflows = shipped(3);
        assert_eq!(
            entries
                .iter()
                .map(|entry| (
                    entry["name"].as_str().unwrap(),
                    entry["packageVersion"].as_str().unwrap(),
                    entry["trust"].as_str().unwrap()
                ))
                .collect::<Vec<_>>(),
            vec![
                (SHIPPED[1].name, experiments.as_str(), "nessa"),
                (SHIPPED[2].name, side_chat.as_str(), "nessa"),
                (SHIPPED[0].name, workspace.as_str(), "nessa"),
                (SHIPPED[3].name, workflows.as_str(), "nessa"),
                ("notes", "1.0.0", "team"),
                ("notes", "1.1.0", "team"),
            ]
        );
        assert!(entries[4].get("description").is_none());
        assert_eq!(entries[4]["digest"], json!(digest));
        let read = payload(
            call(
                &state,
                &session,
                "plugins.getCatalogPackage",
                json!({ "pluginId": "notes", "digest": digest }),
            )
            .await,
        );
        assert_eq!(
            read["package"], package,
            "the bytes read are the bytes approved"
        );
        assert_eq!(read["review"]["trust"], json!("team"));
        assert_eq!(kept.0.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn spec_plugin_018_approval_digest_mismatch_keeps_nothing() {
        let (state, session, kept, _folder) = admin().await;
        let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
        let (_, other) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
        let (calendar, _) = shaped(&state, &session, "calendar", "1.0.0", |_| {}).await;
        for (app, named, bytes) in [
            ("notes", other.as_str(), &package),
            ("notes", digest.as_str(), &calendar),
        ] {
            assert_eq!(
                code_of(
                    call(
                        &state,
                        &session,
                        "plugins.setVersionApproved",
                        json!({ "requestId": "a1", "pluginId": app, "digest": named, "approved": true, "package": bytes }),
                    )
                    .await
                ),
                "plugin_review_stale"
            );
        }
        for params in [
            json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true }),
            json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": false, "package": package }),
            json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package, "transfer": "00000000-0000-0000-0000-000000000000" }),
        ] {
            assert_eq!(
                code_of(call(&state, &session, "plugins.setVersionApproved", params).await),
                "invalid_request"
            );
        }
        assert!(kept.0.lock().unwrap().is_empty());
        assert_eq!(
            listed(&catalogue(&state, &session).await),
            with_shipped(&[])
        );
        let reviewed = payload(
            call(
                &state,
                &session,
                "plugins.review",
                json!({ "package": package }),
            )
            .await,
        );
        assert_eq!(reviewed["trust"], json!("local"));
    }

    #[tokio::test]
    async fn spec_plugin_018_withdrawal_drops_bytes() {
        let (state, session, _kept, _folder) = admin().await;
        let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
        payload(
            call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package }),
            )
            .await,
        );
        assert_eq!(
            payload(
                call(
                    &state,
                    &session,
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a2", "pluginId": "notes", "digest": digest, "approved": false }),
                )
                .await
            ),
            json!({ "requestId": "a2", "changed": true })
        );
        assert_eq!(
            listed(&catalogue(&state, &session).await),
            with_shipped(&[])
        );
        let reviewed = payload(
            call(
                &state,
                &session,
                "plugins.review",
                json!({ "package": package }),
            )
            .await,
        );
        assert_eq!(
            reviewed["trust"],
            json!("local"),
            "an approval is one record"
        );
        assert_eq!(
            code_of(
                call(
                    &state,
                    &session,
                    "plugins.getCatalogPackage",
                    json!({ "pluginId": "notes", "digest": digest }),
                )
                .await
            ),
            "plugin_not_installed"
        );
    }

    #[tokio::test]
    async fn spec_plugin_018_catalogue_leaves_out_installed_and_blocked() {
        let (state, session, _kept, _folder) = admin().await;
        let (notes, notes_digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
        let (later, later_digest) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
        let (sourced, sourced_digest) = shaped(&state, &session, "calendar", "1.0.0", |manifest| {
            manifest["source"] = json!("apps.example.com");
        })
        .await;
        for (request, package, digest, app) in [
            ("a1", &notes, &notes_digest, "notes"),
            ("a2", &later, &later_digest, "notes"),
            ("a3", &sourced, &sourced_digest, "calendar"),
        ] {
            payload(
                call(
                    &state,
                    &session,
                    "plugins.setVersionApproved",
                    json!({ "requestId": request, "pluginId": app, "digest": digest, "approved": true, "package": package }),
                )
                .await,
            );
        }
        payload(
            call(
                &state,
                &session,
                "plugins.setSourceBlocked",
                json!({ "requestId": "b1", "source": "example.com", "blocked": true }),
            )
            .await,
        );
        assert_eq!(
            listed(&catalogue(&state, &session).await),
            with_shipped(&["notes", "notes"])
        );
        payload(
            call(
                &state,
                &session,
                "plugins.install",
                json!({ "requestId": "i1", "package": notes, "reviewedDigest": notes_digest }),
            )
            .await,
        );
        assert_eq!(
            listed(&catalogue(&state, &session).await),
            with_shipped(&[]),
            "an app installed at any version is left out"
        );
        for (digest, app) in [(&later_digest, "notes"), (&sourced_digest, "calendar")] {
            assert_eq!(
                code_of(
                    call(
                        &state,
                        &session,
                        "plugins.getCatalogPackage",
                        json!({ "pluginId": app, "digest": digest }),
                    )
                    .await
                ),
                "plugin_not_installed"
            );
        }
        payload(
            call(
                &state,
                &session,
                "plugins.uninstall",
                json!({ "requestId": "u1", "pluginId": "notes" }),
            )
            .await,
        );
        assert_eq!(
            listed(&catalogue(&state, &session).await).len(),
            SHIPPED.len() + 2
        );
        let read = payload(
            call(
                &state,
                &session,
                "plugins.getCatalogPackage",
                json!({ "pluginId": "notes", "digest": later_digest }),
            )
            .await,
        );
        assert_eq!(read["package"], later);
    }

    #[tokio::test]
    async fn spec_plugin_018_the_largest_catalogue_fits_one_frame() {
        let (state, session, kept, _folder) = admin().await;
        let app = format!("a{}", "b".repeat(63));
        let mut approved = 0;
        let refused = loop {
            assert!(
                approved < nessa_app_package::MAX_APPROVED_VERSIONS,
                "never refused"
            );
            let version = format!("{approved:0>128}");
            let (package, digest) = shaped(&state, &session, &app, &version, |manifest| {
                manifest["requestedCapabilities"] =
                    json!(nessa_types::app_rights::PluginRight::ALL
                        .map(|right| right.as_str())
                        .to_vec());
                manifest["desktop"] = json!(["notifications", "tray"]);
            })
            .await;
            let answer = call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": format!("a{approved}"), "pluginId": app, "digest": digest, "approved": true, "package": package }),
            )
            .await;
            match answer {
                OutgoingMessage::Response(ref response) if response.ok => approved += 1,
                other => break (code_of(other), digest),
            }
        };
        assert_eq!(refused.0, "plugin_rule_limit_reached");
        assert!(approved > 0);
        let answer = call(&state, &session, "plugins.listCatalog", json!({})).await;
        let text = answer.to_wire_text().unwrap();
        assert!(text.len() <= MAX_PAYLOAD_BYTES as usize, "{}", text.len());
        let schema: Value =
            serde_json::from_str(include_str!("../../../../../protocol/product/v1.json")).unwrap();
        let entry = &schema["$defs"]["PluginCatalogueEntry"]["properties"];
        let bound = |field: &str| entry[field]["x-utf8MaxBytes"].as_u64().unwrap() as usize;
        assert_eq!(bound("name"), MAX_SHIPPED_NAME_BYTES);
        assert_eq!(bound("description"), MAX_SHIPPED_DESCRIPTION_BYTES);
        assert_eq!(
            bound("packageVersion"),
            nessa_app_package::MAX_PACKAGE_VERSION_BYTES
        );
        let another =
            bound("pluginId") + bound("name") + bound("description") + bound("packageVersion");
        assert!(
            text.len() + (MAX_SHIPPED_VERSIONS - SHIPPED.len()) * another
                <= MAX_PAYLOAD_BYTES as usize,
            "a full store leaves no room for the versions a later Nessa ships"
        );
        assert_eq!(
            payload(answer)["items"].as_array().unwrap().len(),
            approved + SHIPPED.len()
        );
        let last = kept.0.lock().unwrap().last().unwrap().event.clone();
        assert!(matches!(
            &last,
            nessa_installed_apps::application::AppsEvent::ApprovalChangeFailed {
                digest,
                reason: "team_rules_full",
                ..
            } if *digest == refused.1
        ));
        assert_eq!(
            code_of(
                call(
                    &state,
                    &session,
                    "plugins.getCatalogPackage",
                    json!({ "pluginId": app, "digest": refused.1 }),
                )
                .await
            ),
            "plugin_not_installed"
        );
    }
}

mod admission {
    use super::*;
    use nessa_contract_desk::shapes::{WindowShowParams, WindowShowResult};
    use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
    use nessa_product_values::shapes::EmptyResult;

    use super::super::session_journal_tests::Journal;
    use nessa_app_package::{
        AppEnding, AppVersionPolicyEvaluator, AppsRequester, InlinePackage, VersionAction,
        VersionDecision, VersionFacts,
    };
    use nessa_apps_core::source::AppSource;
    use nessa_auth_adapters::local::{self, BootstrapRequest, GroupStore, RegistryFile, SignInStore};
    use nessa_auth::application::app_credential::{
        AppCredentialSnapshot, AppCredentials, AppReach, AppReaches, AppRights, IssueAppCredential,
    };
    use nessa_auth::application::credential_admin::IssueCredentialOutcome;
    use nessa_auth::application::dto::{
        CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
        OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
    };
    use nessa_auth::application::ports::PortFuture;
    use nessa_auth::application::session::{SessionEvent, SessionRecord};
    use nessa_installed_apps::application::{
        AppCredentialAuthority, AppStore, AppsCaller, CredentialRefusal, IssuedAppCredential,
        SetupChoice,
    };
    use nessa_types::app_identity::ExtensionAppId;
    use nessa_types::app_rights::PluginRight;

    struct Now;
    impl Clock for Now {
        fn unix_milliseconds(&self) -> u64 {
            100_000
        }
    }

    use crate::product::issue_access::tests::{issues_area, with_work_areas};
    use nessa_contract_work::methods::{IssuesGet, IssuesGetError};
    use nessa_contract_work::shapes::{IssuesGetParams, IssuesGetResult};
    use nessa_gateway_work::issues::IssuesArea;

    type Unreadable = Arc<std::sync::atomic::AtomicBool>;

    struct Registry(Arc<local::AppStore>, Unreadable);

    impl AppCredentials for Registry {
        fn verify_app<'a>(
            &'a self,
            evidence: &'a CredentialEvidence,
            audience: &'a AudienceId,
        ) -> PortFuture<'a, AppCredentialSnapshot> {
            self.0.verify_app(evidence, audience)
        }

        fn read_app<'a>(
            &'a self,
            credential: &'a CredentialId,
        ) -> PortFuture<'a, AppCredentialSnapshot> {
            if self.1.load(std::sync::atomic::Ordering::SeqCst) {
                return Box::pin(async { Err(AccessError::Unavailable) });
            }
            self.0.read_app(credential)
        }

        fn live_app<'a>(
            &'a self,
            organization: &'a OrganizationId,
            principal: &'a PrincipalId,
            now: u64,
        ) -> PortFuture<'a, Option<AppCredentialSnapshot>> {
            self.0.live_app(organization, principal, now)
        }
    }

    impl AppCredentialAuthority for Registry {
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
            Box::pin(async { Err(CredentialRefusal::Unavailable) })
        }
        fn sessions(&self) -> &dyn AppCredentials {
            self
        }
        fn principal(
            &self,
            _: &AppsCaller,
            app: &ExtensionAppId,
        ) -> Result<String, CredentialRefusal> {
            Ok(format!("app:{}", app.as_str()))
        }
        fn person(&self) -> Result<String, CredentialRefusal> {
            Ok("owner".into())
        }
    }

    struct Asked {
        cedar: CedarAppVersionPolicy,
        actions: Mutex<Vec<VersionAction>>,
    }

    impl AppVersionPolicyEvaluator for Asked {
        fn decide(&self, facts: &VersionFacts<'_>, action: VersionAction) -> VersionDecision {
            self.actions.lock().unwrap().push(action);
            self.cedar.decide(facts, action)
        }
    }

    struct Gateway {
        folder: tempfile::TempDir,
        file: Arc<RegistryFile>,
        registry: Arc<SignInStore>,
        unreadable: Unreadable,
        secret: String,
        journal: Arc<Journal>,
        asked: Arc<Asked>,
    }

    impl Gateway {
        fn database(&self) -> std::path::PathBuf {
            self.folder.path().join("private").join("apps.sqlite3")
        }

        fn started(&self) -> ProductRouteState {
            self.started_for(fixture(MembershipRole::Admin).0)
        }

        fn started_for(&self, state: ProductRouteState) -> ProductRouteState {
            let apps = InstalledApps::new(
                Box::new(SqliteAppStore::open(&self.database()).unwrap()),
                Arc::new(Kept::default()),
                self.asked.clone(),
                listing_fits,
                catalogue_fits,
            )
            .with_credentials(Arc::new(Registry(
                Arc::new(local::AppStore::new(Arc::clone(&self.file))),
                self.unreadable.clone(),
            )));
            with_apps_area(
                state
                    .with_apps(Arc::new(apps))
                    .with_session_journal(self.journal.clone()),
            )
        }

        fn started_unchecked(&self) -> ProductRouteState {
            self.started().with_settings(
                SessionSettings::new(
                    Duration::from_secs(20),
                    Duration::from_secs(5),
                    Duration::from_secs(600),
                )
                .unwrap(),
            )
        }

        fn rule(&self, request_id: &str, blocked: bool) {
            let mut store = SqliteAppStore::open(&self.database()).unwrap();
            store
                .set_blocked(
                    &AppSource::new("example.com").unwrap(),
                    blocked,
                    &AppsRequester {
                        organization_id: "organization".into(),
                        principal_id: "owner".into(),
                        credential_id: "desktop".into(),
                        audience_id: "gateway".into(),
                        request_id: request_id.into(),
                    },
                )
                .unwrap();
        }

        fn turn_off(&self) {
            self.registry
                .revoke_sync(
                    nessa_auth::application::credential_admin::RevokeCredentialRequest {
                        request_id: "turn-off".into(),
                        issuer_principal_id: "owner".into(),
                        credential_id: "app-notes".into(),
                        revoked_at: 101,
                    },
                )
                .unwrap();
        }

        async fn sign_in(&self) -> (TestPeer, Value) {
            self.sign_in_to(self.started()).await
        }

        async fn sign_in_to(&self, state: ProductRouteState) -> (TestPeer, Value) {
            let state = crate::product::chat_access::tests::with_sessions_area(&state);
            let (socket, mut peer) = test_socket(None);
            tokio::spawn(crate::product::socket::handle_socket(socket, state));
            let challenge = text(peer.message().await);
            peer.input
                .send(Ok(Message::Text(
                    json!({
                        "type": "req", "id": "auth", "method": "connection.authenticate", "params": {
                            "minVersion": 1, "maxVersion": 1,
                            "nonce": challenge["payload"]["nonce"],
                            "credential": self.secret, "client": {"id": "test"},
                            "surface": {"kind": "cli", "instance": "test"}
                        }
                    })
                    .to_string()
                    .into(),
                )))
                .unwrap();
            let answered = text(peer.message().await);
            (peer, answered)
        }
    }

    fn text(message: Message) -> Value {
        let Message::Text(text) = message else {
            panic!("text expected, got {message:?}");
        };
        serde_json::from_str(&text).unwrap()
    }

    fn closed_for(message: Message) -> String {
        let Message::Close(Some(close)) = message else {
            panic!("close expected, got {message:?}");
        };
        let reason: Value = serde_json::from_str(&close.reason).unwrap();
        reason["code"].as_str().unwrap().to_owned()
    }

    async fn with_an_app() -> Gateway {
        with_an_app_that(PluginRight::SessionsRead).await
    }

    async fn with_an_app_that(may: PluginRight) -> Gateway {
        with_an_app_given(may, &[]).await
    }

    async fn with_an_app_given(may: PluginRight, also: &[PluginRight]) -> Gateway {
        with_an_app_lending(may, also, None).await
    }

    async fn with_an_app_lending(
        may: PluginRight,
        also: &[PluginRight],
        tools: Option<Value>,
    ) -> Gateway {
        let folder = tempfile::tempdir().unwrap();
        for private in ["private", "auth"] {
            nessa_local_storage::create_directory(&folder.path().join(private)).unwrap();
        }
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let file = Arc::new(
            RegistryFile::open(
                folder.path().join("auth"),
                "credentials.json",
                policy.clone(),
            )
            .unwrap(),
        );
        let registry = Arc::new(SignInStore::new(Arc::clone(&file)));
        let bootstrap = registry
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: "organization".into(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Ada".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: "organization".into(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "credential".into(),
                issued_at: 99,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "plugins.manage".into(),
                    resource: ResourceDto {
                        organization_id: "organization".into(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let owner = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: registry.as_ref(),
            access: registry.as_ref(),
            clock: &Now,
        }
        .execute(&bootstrap.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();
        let app = ExtensionAppId::new("notes").unwrap();
        let app_store = local::AppStore::new(Arc::clone(&file));
        let IssueCredentialOutcome::Issued { evidence, .. } = app_store
            .issue_app(
                &owner,
                IssueAppCredential {
                    request_id: "c1".into(),
                    credential_id: CredentialId::new("app-notes").unwrap(),
                    app,
                    rights: AppRights::new(may, also),
                    expires_at: 1_000_000,
                },
                &Now,
                policy.as_ref(),
            )
            .await
            .unwrap()
        else {
            panic!("an app credential was expected");
        };
        let gateway = Gateway {
            folder,
            file,
            registry,
            unreadable: Unreadable::default(),
            secret: String::from_utf8(evidence.expose_bytes().to_vec()).unwrap(),
            journal: Arc::default(),
            asked: Arc::new(Asked {
                cedar: CedarAppVersionPolicy::new().unwrap(),
                actions: Mutex::default(),
            }),
        };
        let state = gateway.started();
        let apps = state.accounts.apps.clone().unwrap();
        let made = apps
            .starter("notes".into(), "1.0.0".into(), None)
            .await
            .unwrap();
        let engine = base64::engine::general_purpose::STANDARD;
        let mut manifest: Value =
            serde_json::from_slice(&engine.decode(&made.package.manifest_base64).unwrap()).unwrap();
        manifest["source"] = json!("apps.example.com");
        let asked: Vec<_> = std::iter::once(&may)
            .chain(also)
            .map(|right| right.as_str())
            .collect();
        manifest["requestedCapabilities"] = json!(asked);
        if let Some(tools) = tools {
            manifest["views"] = json!([
                { "id": "phone", "title": "Phone", "places": ["focus"], "tools": tools }
            ]);
        }
        let package = InlinePackage {
            manifest_base64: engine.encode(serde_json::to_vec(&manifest).unwrap()),
            assets: made.package.assets,
        };
        let digest = apps.review(&package).await.unwrap().digest;
        apps.install(
            AppsCaller {
                organization_id: "organization".into(),
                principal_id: "owner".into(),
                credential_id: "credential".into(),
                audience_id: "gateway".into(),
            },
            "i1".into(),
            &package,
            &digest,
            SetupChoice {
                turned_off: Some(vec![]),
                sidebar: false,
            },
        )
        .await
        .unwrap();
        gateway
    }

    #[tokio::test]
    async fn spec_plugin_006_blocked_app_admitted_nothing() {
        let gateway = with_an_app().await;
        let ask = |peer: &TestPeer, id: &str| {
            peer.input
                .send(Ok(Message::Text(
                    json!({ "type": "req", "id": id, "method": "sessions.list", "params": {} })
                        .to_string()
                        .into(),
                )))
                .unwrap()
        };
        let (mut asking, ready) = gateway.sign_in_to(gateway.started_unchecked()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        ask(&asking, "before");
        assert_eq!(text(asking.message().await)["id"], "before");
        let (mut waiting, ready) = gateway.sign_in().await;
        assert_eq!(ready["ok"], true, "{ready}");

        gateway.rule("b1", true);
        ask(&asking, "after");
        assert_eq!(
            closed_for(asking.message().await),
            "authorization_lost",
            "an open session's next request ends it"
        );
        let recheck = tokio::time::timeout(Duration::from_secs(5), waiting.output.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            closed_for(recheck),
            "authorization_lost",
            "a session that asks nothing ends at its recheck"
        );
        let (_, refused) = gateway.sign_in().await;
        assert_eq!(
            refused["error"]["code"], "not_signed_in",
            "a gateway started after the block was stored admits it no more"
        );
        assert!(
            local::AppStore::new(Arc::clone(&gateway.file))
                .app_binding(&CredentialId::new("app-notes").unwrap(), 100)
                .is_ok(),
            "no sweep ran: the credential is live, and the rules alone refuse it"
        );

        let records = gateway.journal.settled(7).await;
        assert!(records.iter().all(|record| {
            record.kind == SessionKind::App
                && record.credential == Some(CredentialId::new("app-notes").unwrap())
                && record.principal.is_some()
        }));
        assert_eq!(denials(&records), ["session.recheck", "sessions.list"]);
        assert_eq!(refusals(&records), ["plugin_blocked"]);

        gateway.rule("b2", false);
        let (_, ready) = gateway.sign_in().await;
        assert_eq!(ready["ok"], true, "{ready}");
    }

    fn denials(records: &[SessionRecord]) -> Vec<&str> {
        let mut denied: Vec<&str> = records
            .iter()
            .filter(|record| record.event == SessionEvent::Denied)
            .map(|record| record.method.as_deref().unwrap())
            .collect();
        denied.sort_unstable();
        denied
    }

    fn refusals(records: &[SessionRecord]) -> Vec<&str> {
        records
            .iter()
            .filter(|record| record.event.as_str() == "refused")
            .map(|record| record.event.code().unwrap())
            .collect()
    }

    #[tokio::test]
    async fn spec_plugin_006_a_half_removed_apps_sign_in_is_refused_for_that_reason() {
        let gateway = with_an_app().await;
        SqliteAppStore::open(&gateway.database())
            .unwrap()
            .begin_ending(&AppEnding {
                app: ExtensionAppId::new("notes").unwrap(),
                operation_id: "op".into(),
                by: AppsRequester {
                    organization_id: "organization".into(),
                    principal_id: "owner".into(),
                    credential_id: "desktop".into(),
                    audience_id: "gateway".into(),
                    request_id: "u1".into(),
                },
                blocked_source: None,
                removed: false,
            })
            .unwrap();
        let (_, refused) = gateway.sign_in().await;
        assert_eq!(refused["error"]["code"], "not_signed_in");
        let records = gateway.journal.settled(1).await;
        assert_eq!(refusals(&records), ["plugin_not_installed"]);
    }

    #[tokio::test]
    async fn spec_plugin_006_an_app_blocked_between_its_sign_in_and_its_session_is_journaled() {
        use crate::product::session_journal::SocketJournal;
        let gateway = with_an_app().await;
        let state = gateway.started_unchecked();
        let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
        let Some(Ok(app)) = crate::product::app_session::authenticate(&state, &evidence).await
        else {
            panic!("the app signs in");
        };
        let journal = SocketJournal::enter(&state, SessionKind::App, app.app_identity().clone())
            .await
            .unwrap();
        gateway.rule("b1", true);
        let (socket, mut peer) = test_socket(None);
        crate::product::app_session::serve(
            socket,
            state,
            app,
            "auth".into(),
            "test".into(),
            Arc::new(journal),
        )
        .await;
        assert_eq!(closed_for(peer.message().await), "authorization_lost");
        let records = gateway.journal.settled(3).await;
        assert_eq!(denials(&records), ["connection.authenticate"]);
    }

    #[tokio::test]
    async fn spec_plugin_006_admission_asks_cedar_one_decision_a_request() {
        let gateway = with_an_app().await;
        let asked = || std::mem::take(&mut *gateway.asked.actions.lock().unwrap());
        asked();
        let (mut peer, ready) = gateway.sign_in_to(gateway.started_unchecked()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        assert_eq!(
            asked(),
            [VersionAction::Install, VersionAction::Install],
            "the sign-in, and the session it opens"
        );
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": "one", "method": "sessions.list", "params": {} })
                    .to_string()
                    .into(),
            )))
            .unwrap();
        assert_eq!(text(peer.message().await)["id"], "one");
        assert_eq!(asked(), [VersionAction::Install]);

        let gateway = with_an_app_that(PluginRight::IssuesChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let asked = || std::mem::take(&mut *gateway.asked.actions.lock().unwrap());
        asked();
        for (method, params) in [
            ("issues.list", json!({ "projectId": board.own })),
            ("issues.get", json!({ "issueId": board.in_own })),
        ] {
            let answered = asked_of(&mut peer, method, method, params).await;
            assert_eq!(answered["ok"], true, "{answered}");
            assert_eq!(asked(), [VersionAction::Install], "{method}");
        }
    }

    struct ReachesNow(Arc<local::AppStore>);

    impl AppReaches for ReachesNow {
        fn reach(
            &self,
            organization: &OrganizationId,
            principal: &PrincipalId,
            _: u64,
        ) -> Result<Option<AppReach>, AccessError> {
            self.0.reach(organization, principal, Now.unix_seconds())
        }
    }

    struct HoldsNothing;

    impl crate::conversation::application::AppHoldings for HoldsNothing {
        fn holds<'a>(
            &'a self,
            _: &'a PrincipalId,
        ) -> crate::conversation::application::ConversationFuture<'a, Vec<PluginRight>> {
            Box::pin(async { Ok(Vec::new()) })
        }
        fn project_of<'a>(
            &'a self,
            _: &'a PrincipalId,
        ) -> crate::conversation::application::ConversationFuture<
            'a,
            Option<crate::conversation::domain::ChannelId>,
        > {
            Box::pin(async { Ok(None) })
        }
    }

    struct Board {
        state: ProductRouteState,
        own: String,
        another: String,
        in_another: String,
        in_own: String,
        channels: Arc<dyn crate::conversation::application::ChannelStore>,
        folder: tempfile::TempDir,
    }

    async fn with_a_board(gateway: &Gateway, state: ProductRouteState) -> Board {
        use crate::conversation::application::ConversationCaller;
        use crate::conversation::domain::{
            ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
        };
        use nessa_apps_core::setup::SetupStep;
        use nessa_auth::application::owner_moves::OwnerMoves;
        use nessa_conversation_stores::infrastructure::{
            CedarConversationAccessPolicy, LocalChannelFolders, LocalChannelStore,
        };
        use nessa_issues::application::{CreateIssue, IssuesService};
        use nessa_issues::domain::{Actor, Description, Labels, Priority, ProjectId, Title};
        use nessa_issues::infrastructure::{
            cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
        };
        use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};

        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let app_store = Arc::new(local::AppStore::new(Arc::clone(&gateway.file)));
        let reaches = Arc::new(ReachesNow(app_store.clone()));
        let access_policy: Arc<dyn crate::conversation::application::ConversationAccessPolicyEvaluator> =
            Arc::new(
                CedarConversationAccessPolicy::new()
                    .unwrap()
                    .with_apps(reaches.clone()),
            );
        let channels: Arc<dyn crate::conversation::application::ChannelStore> =
            Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        let provider = Arc::new(crate::conversation_test_support::ProviderFactory::default());
        let repository = Arc::new(crate::conversation_test_support::MemoryRepository::default());
        let summaries = Arc::new(crate::conversation_test_support::MemorySummaries::default());
        let conversations = crate::conversation::application::ConversationService::with_wiring(
            crate::conversation::application::ConversationDependencies {
                input_files: None,
                access_policy,
                agents: crate::conversation_test_support::mode_agents(
                    provider,
                    Arc::new(crate::conversation_test_support::AcceptingAudit),
                ),
                storage: Arc::new(crate::conversation_test_support::InMemoryStorage::new()),
                metadata: repository.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
                creation_audit: Arc::new(crate::conversation_test_support::AcceptingCreationAudit),
                file_link_audit: Arc::new(
                    crate::conversation_test_support::RecordingFileLinkAudit::default(),
                ),
                turn_origin_audit: Arc::new(
                    crate::conversation_test_support::RecordingTurnOriginAudit::default(),
                ),
                deletion_audit: Arc::new(crate::conversation_test_support::AcceptingDeletionAudit),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(crate::conversation_test_support::MemoryListing {
                    repository,
                    summaries,
                }),
                provider_sessions: crate::conversation_test_support::claude_erasers(),
                deletion_budgets: crate::conversation_test_support::DELETION_BUDGETS,
                message_commit_clock:
                    crate::conversation_test_support::runtime_message_commit_clock(),
                clock: Arc::new(crate::conversation_test_support::TestClock),
                environment: crate::conversation_test_support::in_process_environment(),
            },
            crate::conversation::application::ConversationLimits::default(),
            None,
            crate::conversation::application::ConversationWiring {
                channels: Some(crate::conversation::application::ChannelsWiring {
                    store: channels.clone(),
                    folders: Arc::new(LocalChannelFolders::new(&root, None).unwrap()),
                }),
                settings_audit: Some(Arc::new(
                    crate::conversation_test_support::RecordingSettingsAudit::default(),
                )),
                app_reaches: Some(reaches),
                app_holdings: Some(Arc::new(HoldsNothing)),
                commands: Some(Arc::new(
                    nessa_session_store::RecordStorage::new(root.join("records")).unwrap(),
                )),
                ..Default::default()
            },
        )
        .unwrap();
        let person = ConversationCaller {
            organization_id: OrganizationId::new("organization").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "desktop".into(),
            action_id: "make".into(),
            person: None,
        };
        let issues = Arc::new(IssuesService::new(
            Arc::new(LocalIssueStore::open(&root.join("issues.sqlite3")).unwrap()),
            Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
            Arc::new(SystemWallClock),
        ));
        let itself = app_store
            .app_principal_for(
                &OrganizationId::new("organization").unwrap(),
                &AudienceId::new("gateway").unwrap(),
                &ExtensionAppId::new("notes").unwrap(),
            )
            .unwrap();
        let mut made = Vec::new();
        for name in ["own", "another"] {
            let project = conversations
                .create_channel(
                    person.clone(),
                    person.owner(),
                    name.into(),
                    ChannelRequest {
                        name: ChannelName::new(name).unwrap(),
                        folder: None,
                        defaults: ChannelDefaults {
                            agent: nessa_types::agents::AgentId::CLAUDE,
                            model: ConversationModelId::new("test").unwrap(),
                            mode: ConversationApprovalMode::Auto,
                        },
                        notes: ChannelNotes::new("").unwrap(),
                        resources: ChannelResources::new(vec![]).unwrap(),
                        coordinator_on: false,
                        twin_of: None,
                        made_for: (name == "own").then(|| itself.clone()),
                    },
                )
                .await
                .unwrap()
                .id()
                .to_string();
            let issue = issues
                .create(
                    person.owner(),
                    Actor::Person(person.principal_id.clone()),
                    CreateIssue {
                        named: None,
                        project: ProjectId::new(&project).unwrap(),
                        title: Title::new(name).unwrap(),
                        description: Description::default(),
                        priority: Priority::None,
                        labels: Labels::default(),
                        parent: None,
                        external: Vec::new(),
                        lead: None,
                    },
                    &OwnerMoves::default().steady().await,
                )
                .await
                .unwrap();
            made.push((project, issue.id.to_string()));
        }
        let app = ExtensionAppId::new("notes").unwrap();
        let mut store = SqliteAppStore::open(&gateway.database()).unwrap();
        let install = store.setup(&app).unwrap().unwrap().install_id;
        store
            .record_step(&app, &install, SetupStep::Project, Some(made[0].0.clone()))
            .unwrap();
        Board {
            state: with_work_areas(crate::product::library_door::tests::with_work_follows(
                state
                    .with_groups(
                        Arc::new(GroupStore::new(Arc::clone(&gateway.file))),
                        gateway.registry.clone(),
                    )
                    .with_conversations(Arc::new(conversations))
                    .with_issues(issues),
                None,
            )),
            own: made[0].0.clone(),
            another: made[1].0.clone(),
            in_own: made[0].1.clone(),
            in_another: made[1].1.clone(),
            channels,
            folder,
        }
    }

    async fn asked_of(peer: &mut TestPeer, id: &str, method: &str, params: Value) -> Value {
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": id, "method": method, "params": params })
                    .to_string()
                    .into(),
            )))
            .unwrap();
        let answered = text(peer.message().await);
        assert_eq!(answered["id"], id);
        answered
    }

    #[tokio::test]
    async fn spec_plugin_006_another_projects_issue_refused_to_an_app_is_journaled() {
        let gateway = with_an_app_that(PluginRight::IssuesChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let own = asked_of(
            &mut peer,
            "own",
            "issues.get",
            json!({ "issueId": board.in_own }),
        )
        .await;
        assert_eq!(own["ok"], true, "{own}");
        let other = json!({ "issueId": board.in_another });
        let refused = asked_of(&mut peer, "other", "issues.get", other).await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), ["issues.get"]);
        assert_eq!(records.last().unwrap().kind, SessionKind::App);
    }

    const OWN_CHAT: &str = "10000000-0000-4000-8000-000000000001";
    const NO_CHAT: &str = "10000000-0000-4000-8000-000000000003";

    struct SeesItsOwn;

    #[async_trait::async_trait]
    impl Handle<nessa_contract_desk::methods::WindowShow> for SeesItsOwn {
        async fn handle(
            &self,
            caller: &Caller,
            params: WindowShowParams,
        ) -> Result<WindowShowResult, Refused<nessa_contract_desk::methods::WindowShowError>>
        {
            assert!(matches!(caller.admitted_as(), AdmittedAs::App { .. }));
            if params.session_id != OWN_CHAT {
                return Err(Refused::Because(
                    nessa_contract_desk::methods::WindowShowError::NotFound,
                ));
            }
            Ok(WindowShowResult {
                kind: params.kind,
                session_id: params.session_id,
            })
        }
    }

    async fn that_opens_references(gateway: &Gateway) -> ProductRouteState {
        let state = with_a_board(gateway, gateway.started_unchecked())
            .await
            .state;
        state.with_areas(
            Routes::new().on::<nessa_contract_desk::methods::WindowShow, _>(&Arc::new(SeesItsOwn)),
        )
    }

    #[tokio::test]
    async fn spec_contract_020_an_app_is_told_whether_a_refused_call_may_have_happened() {
        let mut reached = 0;
        for right in [PluginRight::WindowChange, PluginRight::IssuesChange] {
            let gateway = with_an_app_that(right).await;
            let (mut peer, ready) = gateway
                .sign_in_to(that_opens_references(&gateway).await)
                .await;
            let granted = ready["payload"]["methods"].as_array().unwrap();
            for method in ProductMethod::ALL {
                let name = method.as_str();
                let params = json!({ "nonsense": 1 });
                let refused = asked_of(&mut peer, name, name, params).await;
                if !method.changes() || !granted.contains(&json!(name)) {
                    assert_eq!(refused["error"]["applied"], "no", "{refused}");
                    reached += usize::from(granted.contains(&json!(name)));
                }
            }
            if right == PluginRight::WindowChange {
                let params = json!({ "kind": "session", "sessionId": NO_CHAT });
                let refused = asked_of(&mut peer, "open", "window.show", params).await;
                assert_eq!(refused["error"]["code"], "not_found", "{refused}");
                assert_eq!(refused["error"]["applied"], "no", "{refused}");
            }
        }
        assert!(reached >= 2, "{reached} reads were routed");
    }

    #[tokio::test]
    async fn spec_appref_001_an_admitted_app_is_answered_by_the_area_as_an_app() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let state = that_opens_references(&gateway).await;
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(
            ready["payload"]["methods"],
            json!(["connection.get", "window.openTab", "window.show"])
        );
        let chat = |id: &str| json!({ "kind": "session", "sessionId": id });
        let own = asked_of(&mut peer, "own", "window.show", chat(OWN_CHAT)).await;
        assert_eq!(own["payload"], chat(OWN_CHAT), "{own}");
        for (id, params, code) in [
            ("none", chat(NO_CHAT), "not_found"),
            (
                "kind",
                json!({ "kind": "file", "sessionId": OWN_CHAT }),
                "invalid_request",
            ),
        ] {
            let refused = asked_of(&mut peer, id, "window.show", params).await;
            assert_eq!(refused["error"]["code"], code, "{refused}");
        }
    }

    #[tokio::test]
    async fn spec_appright_007_an_app_reads_spend_and_only_one_that_may_sets_a_limit() {
        use crate::product::budgets::{budgeted, holding, ledger, spend};

        let limit = json!({
            "requestId": "limit-1", "ifRevision": 0, "scope": { "kind": "organization" },
            "period": "month", "limitMicros": 5_000_000
        });
        for (may, changes) in [
            (PluginRight::UsageReadEverywhere, false),
            (PluginRight::UsageChangeEverywhere, true),
        ] {
            let gateway = with_an_app_that(may).await;
            let directory = tempfile::tempdir().unwrap();
            let kept = ledger(&directory);
            holding(&kept).await;
            for n in 10..110 {
                spend(&kept, n, "team", "person", 100).await;
            }
            let shared = Arc::new(kept);
            let state = budgeted(gateway.started_unchecked(), Some(shared));
            let state = crate::product::usage::summing(state, None);
            let (mut peer, ready) = gateway.sign_in_to(state).await;
            let mut offered = vec![
                "connection.get",
                "usage.getSummary",
                "budgets.list",
                "usage.listModelRequests",
            ];
            if changes {
                offered.extend(["budgets.set", "budgets.delete"]);
            }
            let mut methods: Vec<String> =
                serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
            methods.sort();
            offered.sort_unstable();
            assert_eq!(methods, offered);

            let past = asked_of(&mut peer, "all", "usage.listModelRequests", json!({})).await;
            assert_eq!(past["error"]["code"], "too_large", "{past}");
            let rows = asked_of(
                &mut peer,
                "rows",
                "usage.listModelRequests",
                json!({ "limit": 2 }),
            )
            .await;
            assert_eq!(
                rows["payload"]["items"].as_array().unwrap().len(),
                2,
                "{rows}"
            );
            let window = json!({ "from": "2026-01-01", "to": "2026-01-02", "by": "organization" });
            let summary = asked_of(&mut peer, "sum", "usage.getSummary", window).await;
            assert_eq!(
                summary["error"]["code"], "unavailable",
                "this gateway keeps no summary, and the call reached the one who says so: {summary}"
            );
            let set = asked_of(&mut peer, "set", "budgets.set", limit.clone()).await;
            let kept = asked_of(&mut peer, "kept", "budgets.list", json!({})).await;
            let limits = kept["payload"]["items"].as_array().unwrap();
            if changes {
                assert_eq!(set["payload"], json!({ "revision": 1 }), "{set}");
                let by = limits[0]["setBy"].as_str().unwrap();
                assert!(by.starts_with("app:"), "{by}");
                let mut gone = limit.clone();
                gone.as_object_mut().unwrap().remove("limitMicros");
                gone["requestId"] = json!("limit-2");
                gone["ifRevision"] = json!(1);
                let removed = asked_of(&mut peer, "gone", "budgets.delete", gone).await;
                assert_eq!(removed["payload"], json!({ "revision": 2 }), "{removed}");
            } else {
                assert_eq!(set["error"]["code"], "not_allowed", "{set}");
                assert!(limits.is_empty(), "{kept}");
                let records = gateway.journal.settled(2).await;
                assert_eq!(denials(&records), ["budgets.set"]);
                let refused = records
                    .iter()
                    .find(|record| record.event == SessionEvent::Denied)
                    .unwrap();
                assert_eq!(
                    refused.target.as_deref(),
                    Some("organization")
                );
            }
        }
    }

    #[cfg(unix)]
    mod boxes_stand_in {
        use nessa_gateway_machines::workspaces::{
            application::{
                BoxFuture, BoxHomes, BoxSetup, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxStore,
                CloudBoxes, GatewayProbe, SetUp,
            },
            domain::{CloudBoxError, CloudBoxId, CloudBoxUrl, MadeFor},
        };
        use std::sync::{Arc, Mutex};
        use workspace_sdk::ports::IConnection;

        #[derive(Default)]
        pub struct Kept(pub Mutex<Vec<CloudBoxAuditEvent>>);
        impl CloudBoxAudit for Kept {
            fn record(&self, event: &CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
                self.0.lock().unwrap().push(event.clone());
                Ok(())
            }
        }
        impl BoxHomes for Kept {
            fn is_home<'a>(
                &'a self,
                _: &'a CloudBoxId,
            ) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
                Box::pin(async { Ok(true) })
            }
        }
        impl GatewayProbe for Kept {
            fn opens<'a>(&'a self, _: &'a CloudBoxUrl) -> BoxFuture<'a, bool> {
                Box::pin(async { false })
            }
        }
        #[async_trait::async_trait]
        impl BoxSetup for Kept {
            async fn check(&self) -> Result<(), CloudBoxError> {
                Ok(())
            }
            async fn install(&self, _: &dyn IConnection, _: MadeFor) -> Result<(), CloudBoxError> {
                Err(CloudBoxError::NotActive)
            }
            async fn enroll(&self, _: &dyn IConnection) -> Result<SetUp, CloudBoxError> {
                Err(CloudBoxError::NotActive)
            }
            async fn start(&self, _: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError> {
                Err(CloudBoxError::NotActive)
            }
            async fn drain(&self, _: &dyn IConnection) -> Result<bool, CloudBoxError> {
                Ok(true)
            }
            async fn reopen(&self, _: &dyn IConnection) -> Result<(), CloudBoxError> {
                Ok(())
            }
            fn port(&self) -> Option<u16> {
                None
            }
        }

        pub fn boxes_over(store: Arc<dyn CloudBoxStore>, kept: Arc<Kept>) -> Arc<CloudBoxes> {
            let boxes = Arc::new(CloudBoxes::new(
                Vec::new(),
                store,
                kept.clone(),
                kept.clone(),
                kept.clone(),
            ));
            boxes.bind_homes(kept);
            boxes
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spec_appright_015_an_app_sees_computers_and_only_one_that_may_forgets_one() {
        use nessa_gateway_machines::remote_gateways::{
            application::{
                AuditUnavailable, RemoteAudit, RemoteCaller, RemoteGateways, RemotePorts,
                RemoteRecord, RemoteStore, StoreFailure,
            },
            domain::{NewRemote, RemoteList},
        };
        use nessa_gateway_machines::{
            devices::application::{Devices, MachineProbe},
            workspaces::{
                application::Workspaces,
                infrastructure::{
                    BoatProvider, FileCloudBoxAudit, FileCloudBoxStore, LocalBoxSettings,
                },
            },
            CloudAccountsArea, CloudBoxesArea, KeptRemotesArea, ThisComputerArea,
        };
        use workspace_sdk::testing::MemoryRetiredKeys;

        #[derive(Default)]
        struct Kept(Mutex<RemoteList>, Mutex<Vec<RemoteRecord>>);
        impl RemoteStore for Kept {
            fn load(&self) -> Result<RemoteList, StoreFailure> {
                Ok(self.0.lock().unwrap().clone())
            }
            fn save(&self, list: &RemoteList) -> Result<(), StoreFailure> {
                *self.0.lock().unwrap() = list.clone();
                Ok(())
            }
        }
        impl RemotePorts for Kept {
            fn free(&self, _: &[u16]) -> Option<u16> {
                Some(4000)
            }
        }
        impl RemoteAudit for Kept {
            fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable> {
                self.1.lock().unwrap().push(record.clone());
                Ok(())
            }
        }

        struct Unread;
        impl MachineProbe for Unread {
            fn read(&self) -> Option<nessa_protocol::lease::MachineReport> {
                None
            }
        }

        let reads = [
            "gateway.getHealth",
            "gateway.getReach",
            "gateway.getActivity",
            "machines.getOverview",
            "remoteGateways.list",
            "boxes.getProvider",
            "boxes.list",
        ];
        let changes = [
            "remoteGateways.remove",
            "boxes.setProvider",
            "boxes.wake",
            "boxes.sleep",
            "boxes.rename",
            "boxes.delete",
            "boxes.remove",
        ];
        for (may, changing) in [
            (PluginRight::MachinesReadEverywhere, false),
            (PluginRight::MachinesChangeEverywhere, true),
        ] {
            let gateway = with_an_app_that(may).await;
            let kept = Arc::new(Kept::default());
            let remotes = RemoteGateways::new(
                kept.clone(),
                kept.clone(),
                kept.clone(),
                Arc::new(|| 100),
                Arc::new(|| "box-1".into()),
            );
            remotes
                .add(
                    NewRemote {
                        ssh_alias: "box".into(),
                        gateway_id: "far".into(),
                        build_version: "1".into(),
                        credential: "far-secret".into(),
                    },
                    RemoteCaller {
                        organization_id: "organization".into(),
                        principal_id: "owner".into(),
                        credential_id: "cli".into(),
                    },
                )
                .unwrap();
            let place = tempfile::tempdir().unwrap();
            let clouds = CloudAccountsArea {
                workspaces: Workspaces::new(
                    Arc::new(LocalBoxSettings),
                    Arc::new(BoatProvider {
                        api_base: "https://boat.invalid".into(),
                        image: None,
                        retired: Arc::new(MemoryRetiredKeys::default()),
                    }),
                    Arc::new(FileCloudBoxAudit::new(place.path().into())),
                ),
            };
            let computer = ThisComputerArea {
                devices: Arc::new(Devices::new(Arc::new(Unread))),
            };
            let kept_remotes = KeptRemotesArea::new(Arc::new(remotes));
            let cloud_boxes = CloudBoxesArea {
                boxes: boxes_stand_in::boxes_over(
                    Arc::new(FileCloudBoxStore::new(place.path().join("cloud-boxes"))),
                    Arc::default(),
                ),
            };
            let state = gateway
                .started_unchecked()
                .with_areas(cloud_boxes.routes())
                .with_areas(kept_remotes.routes())
                .with_areas(clouds.routes())
                .with_areas(computer.routes());
            let (mut peer, ready) = gateway.sign_in_to(state).await;
            let mut offered = reads.to_vec();
            offered.push("connection.get");
            if changing {
                offered.extend(changes);
            }
            offered.sort_unstable();
            let mut methods: Vec<String> =
                serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
            methods.sort();
            assert_eq!(methods, offered);

            for method in [
                "gateway.getHealth",
                "gateway.getReach",
                "gateway.getActivity",
                "machines.getOverview",
            ] {
                let read = asked_of(&mut peer, method, method, json!({})).await;
                assert_eq!(read["ok"], true, "{read}");
            }
            let far = asked_of(&mut peer, "far", "remoteGateways.list", json!({})).await;
            assert_eq!(far["payload"]["items"][0]["remoteGatewayId"], "box-1", "{far}");
            assert!(!far.to_string().contains("far-secret"), "{far}");
            let key = asked_of(
                &mut peer,
                "key",
                "remoteGateways.getCredential",
                json!({ "remoteGatewayId": "box-1" }),
            )
            .await;
            assert_eq!(key["error"]["code"], "not_allowed", "{key}");

            for method in &changes[1..] {
                let (params, admitted) = match method {
                    &"boxes.setProvider" => {
                        (json!({ "cloud": "agent37" }), "box_provider_not_connected")
                    }
                    _ => (json!({}), "invalid_request"),
                };
                let answer = asked_of(&mut peer, method, method, params).await;
                let code = if changing { admitted } else { "not_allowed" };
                assert_eq!(answer["error"]["code"], code, "{method}: {answer}");
            }
            let gone = asked_of(
                &mut peer,
                "gone",
                "remoteGateways.remove",
                json!({ "remoteGatewayId": "box-1" }),
            )
            .await;
            let after = asked_of(&mut peer, "after", "remoteGateways.list", json!({})).await;
            let left = after["payload"]["items"].as_array().unwrap().len();
            let records = kept.1.lock().unwrap().clone();
            if changing {
                assert_eq!(gone["payload"]["remoteGatewayId"], "box-1", "{gone}");
                assert_eq!((left, records.len()), (0, 2));
                assert!(records[1].caller.principal_id.starts_with("app:"));
            } else {
                assert_eq!(gone["error"]["code"], "not_allowed", "{gone}");
                assert_eq!((left, records.len()), (1, 1));
            }
        }
    }

    #[tokio::test]
    async fn an_app_that_may_is_told_when_its_gateway_has_no_such_method() {
        for (may, method) in [
            (PluginRight::MachinesReadEverywhere, "boxes.list"),
            (PluginRight::UsageReadEverywhere, "budgets.list"),
        ] {
            let gateway = with_an_app_that(may).await;
            let state = gateway.started_unchecked();
            let (mut peer, _) = gateway.sign_in_to(state).await;
            let answer = asked_of(&mut peer, "none", method, json!({})).await;
            assert_eq!(answer["error"]["code"], "not_supported", "{answer}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spec_appright_015_a_box_change_is_kept_under_the_apps_name() {
        use boxes_stand_in::{boxes_over, Kept};
        use nessa_cloud_box_core::Life;
        use nessa_gateway_machines::workspaces::{
            application::{CloudBoxAction, CloudBoxStore},
            domain::{
                AccountName, Cloud, CloudBoxId, CloudBoxName, CloudBoxRecord, MadeFor, MadeFrom,
                Power,
            },
            infrastructure::FileCloudBoxStore,
        };

        let id = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
        let held = CloudBoxId::parse(id).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let store = Arc::new(FileCloudBoxStore::new(folder.path().join("cloud-boxes")));
        store
            .save(&CloudBoxRecord {
                box_id: held,
                name: CloudBoxName::new("Cloud box").unwrap(),
                cloud: Cloud::Boat,
                account: AccountName::parse("login:saurav").unwrap(),
                made_from: MadeFrom {
                    template: "small".into(),
                    environment: "nessa".into(),
                },
                life: Life::begun(),
                url: None,
                made_for: MadeFor::Person,
                power: Power::MayRun,
                created_at_ms: 1,
                updated_at_ms: 1,
            })
            .unwrap();
        let kept = Arc::new(Kept::default());
        let boxes = boxes_over(store, kept.clone());

        let gateway = with_an_app_that(PluginRight::MachinesChangeEverywhere).await;
        let state = gateway.started_unchecked();
        let area = nessa_gateway_machines::CloudBoxesArea { boxes };
        let state = state.with_areas(area.routes());
        let (mut peer, _) = gateway.sign_in_to(state).await;
        let listed = asked_of(&mut peer, "list", "boxes.list", json!({})).await;
        assert_eq!(listed["payload"]["complete"], true, "{listed}");
        let gone = asked_of(&mut peer, "gone", "boxes.delete", json!({ "boxId": id })).await;
        assert_eq!(gone["error"]["code"], "box_in_use", "{gone}");
        let records = kept.0.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].action, CloudBoxAction::RemoveRefused);
        assert!(records[0].initiator.starts_with("app:"), "{records:?}");
    }

    const OPEN_TERMINAL: &str = "t_cccccccccccccccccccccccccccccccc";

    #[derive(Default)]
    struct OneTerminal {
        told: std::sync::atomic::AtomicUsize,
    }

    impl OneTerminal {
        fn tell<E>(
            &self,
            caller: &Caller,
            terminal: &str,
            unknown: E,
        ) -> Result<EmptyResult, Refused<E>> {
            assert!(matches!(
                caller.admitted_as(),
                AdmittedAs::App { person, .. } if person.as_str() == "owner"
            ));
            if terminal != OPEN_TERMINAL {
                return Err(Refused::Because(unknown));
            }
            self.told.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(EmptyResult {})
        }
    }

    macro_rules! told_of_the_terminal {
        ($($method:ident $params:ident $error:ident)*) => {$(
            #[async_trait::async_trait]
            impl Handle<nessa_contract_desk::methods::$method> for OneTerminal {
                async fn handle(
                    &self,
                    caller: &Caller,
                    params: nessa_contract_desk::shapes::$params,
                ) -> Result<EmptyResult, Refused<nessa_contract_desk::methods::$error>> {
                    let unknown = nessa_contract_desk::methods::$error::TerminalNotFound;
                    self.tell(caller, &params.terminal_id, unknown)
                }
            }
        )*};
    }

    told_of_the_terminal! {
        TerminalsWrite TerminalsWriteParams TerminalsWriteError
        TerminalsRename TerminalsRenameParams TerminalsRenameError
        TerminalsClose TerminalsCloseParams TerminalsCloseError
    }

    #[tokio::test]
    async fn spec_appright_017_a_terminal_change_is_journaled_first_or_not_made() {
        use nessa_contract_desk::methods::{TerminalsClose, TerminalsRename, TerminalsWrite};

        let gateway = with_an_app_that(PluginRight::TerminalsChangeEverywhere).await;
        let terminal = Arc::new(OneTerminal::default());
        let routes = Routes::new()
            .on::<TerminalsWrite, _>(&terminal)
            .on::<TerminalsRename, _>(&terminal)
            .on::<TerminalsClose, _>(&terminal);
        let state = gateway.started_unchecked().with_areas(routes);
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        let mut methods: Vec<String> =
            serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
        methods.sort();
        assert_eq!(
            methods,
            ["connection.get", "terminals.close", "terminals.rename", "terminals.write"]
        );
        let changes = |id: &str| {
            [
                (
                    "terminals.write",
                    json!({ "terminalId": id, "data": "c2VjcmV0" }),
                ),
                (
                    "terminals.rename",
                    json!({ "terminalId": id, "title": "x" }),
                ),
                ("terminals.close", json!({ "terminalId": id })),
            ]
        };
        let unknown = format!("t_{}", "a".repeat(32));
        let [typed, ..] = changes(&unknown);
        assert_eq!(
            code_asked(&mut peer, "type", typed.0, typed.1).await,
            "terminal_not_found"
        );
        let records = gateway.journal.settled(3).await;
        let kept = &records[1];
        assert_eq!(kept.event, SessionEvent::Allowed);
        assert_eq!(kept.method.as_deref(), Some("terminals.write"));
        let app = kept.app.as_ref().unwrap();
        assert_eq!(app.acts_for.as_str(), "owner");
        assert_eq!(kept.target.as_deref(), Some(unknown.as_str()));
        assert!(!format!("{records:?}").contains("c2VjcmV0"));
        assert_eq!(denials(&records), ["terminals.write"]);

        let told = || terminal.told.load(std::sync::atomic::Ordering::SeqCst);
        for (method, params) in changes(OPEN_TERMINAL) {
            assert_eq!(
                code_asked(&mut peer, method, method, params).await,
                "answered"
            );
        }
        assert_eq!(told(), 3);
        gateway
            .journal
            .broken
            .store(true, std::sync::atomic::Ordering::SeqCst);
        for (method, params) in changes(OPEN_TERMINAL) {
            assert_eq!(
                code_asked(&mut peer, method, method, params).await,
                "audit_unavailable"
            );
        }
        assert_eq!(told(), 3);
    }

    async fn lending_a_terminal(may: PluginRight) -> (Gateway, ProductRouteState, Arc<OneTerminal>) {
        use nessa_contract_desk::methods::{TerminalsClose, TerminalsRename};

        let tools = json!([
            {
                "name": "name-it",
                "description": "Name the terminal",
                "call": { "method": "terminals.rename", "at": "terminalId" },
                "input": { "title": { "type": "string", "description": "Its name" } },
            },
            {
                "name": "close-this",
                "description": "Close one terminal",
                "call": {
                    "method": "terminals.close",
                    "params": { "terminalId": OPEN_TERMINAL },
                },
            },
            {
                "name": "watch",
                "description": "Follow the chats",
                "call": { "method": "sessions.followList" },
            },
            {
                "name": "people",
                "description": "A call no plugin may make",
                "call": { "method": "people.list" },
            },
        ]);
        let gateway = with_an_app_lending(may, &[], Some(tools)).await;
        let terminal = Arc::new(OneTerminal::default());
        let routes = Routes::new()
            .on::<TerminalsRename, _>(&terminal)
            .on::<TerminalsClose, _>(&terminal);
        let state = gateway.started_unchecked().with_areas(routes);
        (gateway, state, terminal)
    }

    async fn app_principal(gateway: &Gateway, state: &ProductRouteState) -> PrincipalId {
        let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
        let Some(Ok(app)) = crate::product::app_session::authenticate(state, &evidence).await
        else {
            panic!("the app signs in");
        };
        app.app_identity().context().principal_id().clone()
    }

    #[tokio::test]
    async fn spec_lent_003_a_use_is_the_plugins_own_call_with_what_it_fixed() {
        use crate::product::lent_tools::{tests as lent, UseRefused};
        use nessa_app_package::InputRefused;

        let (gateway, state, terminal) =
            lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
        let principal = app_principal(&gateway, &state).await;
        let phone = |at| lent::phone(at, &principal);
        let told = || terminal.told.load(std::sync::atomic::Ordering::SeqCst);
        let named = json!({ "title": "x" });
        let at = Some(OPEN_TERMINAL);
        let used = lent::uses(&state, phone(at), "notes/name-it", named.clone()).await;
        assert_eq!(used, Ok(json!({})));
        let used = lent::uses(&state, phone(None), "notes/close-this", json!({})).await;
        assert_eq!(used, Ok(json!({})));
        assert_eq!(told(), 2);

        let elsewhere = json!({ "title": "x", "terminalId": "another" });
        let one = "terminalId".to_owned();
        for (at, name, added, refused) in [
            (None, "notes/name-it", named.clone(), UseRefused::NotLent),
            (at, "notes/nothing", json!({}), UseRefused::NotLent),
            (
                at,
                "notes/name-it",
                elsewhere,
                UseRefused::Input(InputRefused::NotTaken(one)),
            ),
        ] {
            assert_eq!(lent::uses(&state, phone(at), name, added).await, Err(refused));
        }
        for (name, code) in [("notes/watch", "not_allowed"), ("notes/people", "not_allowed")] {
            let used = lent::uses(&state, phone(at), name, json!({})).await;
            assert!(
                matches!(&used, Err(UseRefused::Call { code: said, .. }) if said == code),
                "{used:?}"
            );
        }
        gateway.turn_off();
        let used = lent::uses(&state, phone(at), "notes/name-it", named).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
            "{used:?}"
        );
        assert_eq!(told(), 2);
        assert_eq!(
            calls_kept(&gateway.journal.settled(8).await),
            [
                (SessionEvent::Allowed, "terminals.rename".to_owned()),
                (SessionEvent::Allowed, "terminals.close".to_owned()),
                (SessionEvent::Denied, "sessions.followList".to_owned()),
                (SessionEvent::Denied, "people.list".to_owned()),
            ]
        );
    }

    #[derive(Default)]
    struct TapsAsked(Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl Handle<nessa_contract_machines::methods::SimulatorsTap> for TapsAsked {
        async fn handle(
            &self,
            _caller: &Caller,
            params: nessa_contract_machines::shapes::SimulatorTapParams,
        ) -> Result<EmptyResult, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
        {
            self.0.lock().unwrap().push(params.request_id);
            Ok(EmptyResult {})
        }
    }

    #[tokio::test]
    async fn spec_lent_003_each_use_names_its_own_request() {
        use crate::product::lent_tools::tests as lent;
        use nessa_contract_machines::methods::SimulatorsTap;

        let text = |what: &str| json!({ "type": "string", "description": what });
        let tool = |name: &str, input: Value| {
            json!({
                "name": name,
                "description": "Tap something",
                "call": { "method": "simulators.tap", "at": "simulatorId" },
                "input": input,
            })
        };
        let tools = json!([
            tool("tap", json!({ "elementId": text("What to tap") })),
            tool(
                "tap-once",
                json!({ "elementId": text("What to tap"), "requestId": text("Which tap") }),
            ),
        ]);
        let right = PluginRight::SimulatorsChangeEverywhere;
        let gateway = with_an_app_lending(right, &[], Some(tools)).await;
        let taps = Arc::new(TapsAsked::default());
        let routes = Routes::new().on::<SimulatorsTap, _>(&taps);
        let state = gateway.started_unchecked().with_areas(routes);
        let principal = app_principal(&gateway, &state).await;
        let named = json!({ "elementId": "e2", "requestId": "mine" });
        for (name, added) in [
            ("notes/tap", json!({ "elementId": "e2" })),
            ("notes/tap", json!({ "elementId": "e2" })),
            ("notes/tap-once", named),
        ] {
            let phone = lent::phone(Some("A-PHONE"), &principal);
            assert_eq!(lent::uses(&state, phone, name, added).await, Ok(json!({})));
        }
        let asked = taps.0.lock().unwrap().clone();
        assert_eq!(asked.len(), 3);
        assert_ne!(asked[0], asked[1]);
        assert_eq!(asked[2], "mine");
    }

    #[tokio::test]
    async fn spec_lent_004_a_use_is_recorded_first_or_not_made() {
        use crate::product::lent_tools::{tests as lent, UseRefused};

        let (gateway, state, terminal) =
            lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
        let principal = app_principal(&gateway, &state).await;
        let phone = || lent::phone(Some(OPEN_TERMINAL), &principal);
        let named = json!({ "title": "secret words" });
        lent::uses(&state, phone(), "notes/name-it", named.clone())
            .await
            .unwrap();
        let records = gateway.journal.settled(1).await;
        let kept = &records[0];
        assert_eq!(kept.event, SessionEvent::Allowed);
        assert_eq!(kept.method.as_deref(), Some("terminals.rename"));
        let app = kept.app.as_ref().unwrap();
        assert_eq!(app.acts_for.as_str(), "owner");
        assert_eq!(kept.target.as_deref(), Some(OPEN_TERMINAL));
        let asked = kept.asked_by.as_ref().unwrap();
        assert_eq!((asked.chat.as_str(), asked.tool.as_str()), (lent::CHAT, "notes/name-it"));
        assert!(!format!("{records:?}").contains("secret words"));

        gateway
            .journal
            .broken
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let used = lent::uses(&state, phone(), "notes/name-it", named).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "audit_unavailable"),
            "{used:?}"
        );
        assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn spec_lent_004_a_use_whose_companion_or_agent_is_gone_by_admission_is_denied() {
        use crate::product::lent_tools::{tests as lent, UseRefused};
        use crate::product::session_journal::MayGoOn;

        let (gateway, state, terminal) =
            lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
        let principal = app_principal(&gateway, &state).await;
        for (code, said) in [
            ("not_lent", UseRefused::NotLent),
            ("unavailable", UseRefused::Unavailable),
        ] {
            let phone = lent::phone(Some(OPEN_TERMINAL), &principal);
            let named = json!({ "title": "x" });
            let gone = move || -> MayGoOn { Box::pin(async move { Err(code) }) };
            let used = lent::uses_while(&state, phone, "notes/name-it", named, gone).await;
            assert_eq!(used, Err(said));
        }
        assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 0);
        let denied = || (SessionEvent::Denied, "terminals.rename".to_owned());
        assert_eq!(calls_kept(&gateway.journal.settled(4).await), [denied(), denied()]);
    }

    #[tokio::test]
    async fn spec_lent_003_a_right_the_plugin_lacks_refuses_the_use() {
        use crate::product::lent_tools::{tests as lent, UseRefused};

        let (gateway, state, terminal) = lending_a_terminal(PluginRight::SessionsRead).await;
        let principal = app_principal(&gateway, &state).await;
        let phone = lent::phone(Some(OPEN_TERMINAL), &principal);
        let used = lent::uses(&state, phone, "notes/name-it", json!({ "title": "x" })).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
            "{used:?}"
        );
        assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            calls_kept(&gateway.journal.settled(1).await),
            [(SessionEvent::Denied, "terminals.rename".to_owned())]
        );
    }

    #[derive(Default)]
    struct TapsBy(Mutex<Vec<(String, Value)>>);

    #[async_trait::async_trait]
    impl Handle<nessa_contract_machines::methods::SimulatorsTap> for TapsBy {
        async fn handle(
            &self,
            caller: &Caller,
            params: nessa_contract_machines::shapes::SimulatorTapParams,
        ) -> Result<EmptyResult, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
        {
            let spot = params.spot.unwrap();
            let tapped = json!([params.simulator_id, spot.x, spot.y]);
            let by = caller.principal().as_str().to_owned();
            self.0.lock().unwrap().push((by, tapped));
            Ok(EmptyResult {})
        }
    }

    async fn lending_the_simulator() -> (
        Gateway,
        ProductRouteState,
        Arc<super::route_fixture::Authority>,
        Arc<TapsBy>,
    ) {
        let gateway = with_an_app_that(PluginRight::SessionsRead).await;
        let (state, authority) = fixture(MembershipRole::Admin);
        let taps = Arc::new(TapsBy::default());
        let routes = Routes::new().on::<nessa_contract_machines::methods::SimulatorsTap, _>(&taps);
        let state = gateway.started_for(state).with_areas(routes);
        (gateway, state, authority, taps)
    }

    #[tokio::test]
    async fn spec_lent_009_a_use_of_nessas_tool_is_the_persons_call_kept_as_the_agents_ask() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, _authority, taps) = lending_the_simulator().await;
        let session = authenticate(&state).await;
        let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
        let middle = json!({ "x": 5000, "y": 2500 });
        let used = lent::uses(&state, phone(), "nessa/tap", middle.clone()).await;
        assert_eq!(used, Ok(json!({})));
        let tapped = ("principal".to_owned(), json!([lent::PHONE, 5000, 2500]));
        assert_eq!(*taps.0.lock().unwrap(), [tapped]);
        let records = gateway.journal.settled(1).await;
        let kept = &records[0];
        assert_eq!(kept.event, SessionEvent::Allowed);
        assert_eq!(kept.method.as_deref(), Some("simulators.tap"));
        assert_eq!(kept.target.as_deref(), Some(lent::PHONE));
        assert_eq!(kept.principal.as_ref().unwrap().as_str(), "principal");
        assert_eq!(kept.credential.as_ref().unwrap().as_str(), "credential");
        let asked = kept.asked_by.as_ref().unwrap();
        assert_eq!((asked.chat.as_str(), asked.tool.as_str()), (lent::CHAT, "nessa/tap"));

        let broken = &gateway.journal.broken;
        broken.store(true, std::sync::atomic::Ordering::SeqCst);
        let used = lent::uses(&state, phone(), "nessa/tap", middle).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "audit_unavailable"),
            "{used:?}"
        );
        assert_eq!(taps.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn spec_lent_011_a_view_hears_the_numbers_of_a_use_once_it_is_recorded() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::session_journal::MayGoOn;
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, _authority, _taps) = lending_the_simulator().await;
        let session = authenticate(&state).await;
        let (terminals, of_app, _) = lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
        let principal = app_principal(&terminals, &of_app).await;
        let heard = Arc::new(Mutex::new(Vec::new()));
        let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
        let using = |state: &ProductRouteState, beside, name: &'static str, added, may: Result<(), &'static str>| {
            let (state, heard) = (state.clone(), heard.clone());
            async move {
                let may_go_on = move || -> MayGoOn { Box::pin(async move { may.map(|()| None) }) };
                let hears = move |sent: Vec<nessa_session_view::view::CompanionUseNumber>| {
                    let sent = sent.into_iter().map(|one| (one.name, one.value));
                    heard.lock().unwrap().push(sent.collect::<Vec<_>>());
                };
                lent::uses_told(&state, beside, name, added, may_go_on, hears).await
            }
        };
        let middle = || json!({ "x": 5000, "y": 2500 });
        using(&state, phone(), "nessa/tap", middle(), Ok(())).await.unwrap();
        let place = lent::phone(Some(OPEN_TERMINAL), &principal);
        let secret = json!({ "title": "secret words" });
        using(&of_app, place, "notes/name-it", secret, Ok(())).await.unwrap();
        let told = vec![vec![("x".to_owned(), 5000), ("y".to_owned(), 2500)], vec![]];
        assert_eq!(*heard.lock().unwrap(), told);

        let gone = using(&state, phone(), "nessa/tap", middle(), Err("not_lent"));
        gone.await.unwrap_err();
        let broken = &gateway.journal.broken;
        broken.store(true, std::sync::atomic::Ordering::SeqCst);
        let unkept = using(&state, phone(), "nessa/tap", middle(), Ok(()));
        unkept.await.unwrap_err();
        assert_eq!(*heard.lock().unwrap(), told);
    }

    struct Sideways;

    #[async_trait::async_trait]
    impl Handle<nessa_contract_machines::methods::SimulatorsTap> for Sideways {
        async fn handle(
            &self,
            _: &Caller,
            _: nessa_contract_machines::shapes::SimulatorTapParams,
        ) -> Result<EmptyResult, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
        {
            use nessa_contract_machines::{methods::SimulatorsTapError, shapes};
            let reason = "Turn it upright and try again.".to_owned();
            let details = shapes::SimulatorFailedDetails { reason };
            Err(Refused::Because(SimulatorsTapError::SimulatorFailed(details)))
        }
    }

    #[tokio::test]
    async fn spec_lent_003_a_refusals_reason_goes_to_the_agent() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use nessa_session_view::view::CompanionLends;

        let gateway = with_an_app_that(PluginRight::SessionsRead).await;
        let (state, _authority) = fixture(MembershipRole::Admin);
        let routes = Routes::new()
            .on::<nessa_contract_machines::methods::SimulatorsTap, _>(&Arc::new(Sideways));
        let state = gateway.started_for(state).with_areas(routes);
        let session = authenticate(&state).await;
        let phone = lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
        let at = json!({ "x": 1, "y": 2 });
        let refused = UseRefused::Call {
            code: "simulator_failed".to_owned(),
            message: "Turn it upright and try again.".to_owned(),
        };
        assert_eq!(lent::uses(&state, phone, "nessa/tap", at).await, Err(refused));
    }

    #[tokio::test]
    async fn spec_lent_009_a_use_of_nessas_tool_no_longer_lent_is_denied_to_the_agent() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use crate::product::session_journal::MayGoOn;
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, _authority, taps) = lending_the_simulator().await;
        let session = authenticate(&state).await;
        let phone = lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
        let spot = json!({ "x": 1, "y": 1 });
        let gone = || -> MayGoOn { Box::pin(async { Err("not_lent") }) };
        let used = lent::uses_while(&state, phone, "nessa/tap", spot, gone).await;
        assert_eq!(used, Err(UseRefused::NotLent));
        assert!(taps.0.lock().unwrap().is_empty());
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), ["simulators.tap"]);
        let denied = |one: &&SessionRecord| one.event == SessionEvent::Denied;
        let kept = records.iter().find(denied).unwrap();
        assert_eq!(kept.asked_by.as_ref().unwrap().tool, "nessa/tap");
    }

    #[tokio::test]
    async fn spec_lent_009_a_sign_in_that_cannot_be_read_now_is_not_kept_as_a_denial() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, _authority, taps) = lending_the_simulator().await;
        let mut held = Held::through(&authenticate(&state).await);
        held.may_still = Err(AccessError::Unavailable);
        let phone = lent::nessas_phone(held, CompanionLends::Everything);
        let used = lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 })).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "busy"),
            "{used:?}"
        );
        assert!(taps.0.lock().unwrap().is_empty());
        let records = gateway.journal.settled(1).await;
        assert!(denials(&records).is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn spec_lent_009_signing_out_of_the_browser_ends_what_its_view_lends() {
        use super::super::subscriptions::provider_probe::signed_in_browser;
        use crate::product::lent_tools::{tests as lent, UseRefused};
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, _authority, taps) = lending_the_simulator().await;
        let session = authenticate(&state).await;
        let (browser, present) = signed_in_browser(state.clone(), &session);
        let standing = || {
            let asks = crate::product::areas::standing_of(&browser);
            nessa_gateway_frame::Standing::new(session.clone(), asks)
        };
        let tap = || {
            let phone = lent::nessas_phone(standing(), CompanionLends::Everything);
            lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 }))
        };
        assert_eq!(tap().await, Ok(json!({})));
        present.store(false, std::sync::atomic::Ordering::SeqCst);
        let used = tap().await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
            "{used:?}"
        );
        assert_eq!(taps.0.lock().unwrap().len(), 1);
        let records = gateway.journal.settled(4).await;
        assert_eq!(denials(&records), ["simulators.tap"]);
    }

    #[tokio::test]
    async fn spec_lent_009_a_sign_in_that_ended_or_lost_the_right_uses_nothing() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use nessa_auth::domain::MembershipStatus;
        use nessa_session_view::view::CompanionLends;

        let (gateway, state, authority, taps) = lending_the_simulator().await;
        let not_allowed = |used: Result<Value, UseRefused>| {
            let is_so = matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed");
            assert!(is_so, "{used:?}");
        };
        let taps_in = |phone| lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 }));
        let session = authenticate(&state).await;
        let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);

        let grants = &nessa_types::permissions::person_and(&[]);
        *authority.snapshot.lock().unwrap() =
            snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
        not_allowed(taps_in(phone()).await);
        let records = gateway.journal.settled(1).await;
        let kept = &records[0];
        assert_eq!(kept.event, SessionEvent::Denied);
        assert_eq!(kept.target.as_deref(), Some(lent::PHONE));
        assert_eq!(kept.asked_by.as_ref().unwrap().tool, "nessa/tap");
        assert_eq!(denials(&records), ["simulators.tap"]);

        authority.now.store(201, std::sync::atomic::Ordering::SeqCst);
        let used = taps_in(phone()).await;
        let signed_out = matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_signed_in");
        assert!(signed_out, "{used:?}");
        let records = gateway.journal.settled(4).await;
        assert_eq!(denials(&records), ["simulators.tap", "simulators.tap"]);
        assert!(taps.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn spec_lent_010_what_is_lent_follows_what_the_view_lends() {
        use crate::product::lent_tools::tests::{self as lent, Held};
        use crate::product::lent_tools::UseRefused;
        use nessa_session_view::view::CompanionLends;

        let (_gateway, state, _authority, taps) = lending_the_simulator().await;
        let session = authenticate(&state).await;
        let phone = |lends| lent::nessas_phone(Held::through(&session), lends);
        let names = |lends| lent::names(&state, phone(lends));
        let reads = ["nessa/look", "nessa/items"];
        let everything = names(CompanionLends::Everything).await;
        assert_eq!(everything.len(), 7);
        assert_eq!(everything[..2], reads);
        assert_eq!(names(CompanionLends::Reading).await, reads);
        assert!(names(CompanionLends::Nothing).await.is_empty());
        let phone = phone(CompanionLends::Reading);
        let used = lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 })).await;
        assert_eq!(used, Err(UseRefused::NotLent));
        assert!(taps.0.lock().unwrap().is_empty());
    }

    fn calls_kept(records: &[SessionRecord]) -> Vec<(SessionEvent, String)> {
        let calls = records.iter().filter(|record| record.app.is_some());
        calls
            .map(|record| (record.event, record.method.clone().unwrap()))
            .collect()
    }

    async fn with_voice_and_chats(
        gateway: &Gateway,
    ) -> (
        ProductRouteState,
        Arc<super::voice_tests::Memory>,
        Arc<super::voice_tests::Kept>,
        String,
    ) {
        use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;

        let (calls, memory, kept) = super::voice_tests::voice();
        let state = gateway.started_unchecked();
        let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
        let Some(Ok(app)) = crate::product::app_session::authenticate(&state, &evidence).await
        else {
            panic!("the app signs in");
        };
        let context = app.app_identity().context();
        let own = context.principal_id().as_str().to_owned();
        let made_for = owned_conversation(MADE_FOR_CHAT, "owner")
            .in_project_made_for(Some(context.principal_id().clone()));
        let state = state.with_passive_read(
            Arc::new(UnpairedBinding),
            repository_of(vec![
                owned_conversation(OWN_CHAT, &own),
                made_for,
                owned_conversation(PERSONS_CHAT, "owner"),
                deleted_conversation(DELETED_CHAT, &own),
            ]),
            Arc::new(GrantedConversation(OWN_CHAT.into())),
            Arc::new(
                CedarConversationAccessPolicy::new()
                    .unwrap()
                    .with_apps(Arc::new(ReachesNow(Arc::new(local::AppStore::new(
                        Arc::clone(&gateway.file),
                    ))))),
            ),
        );
        let state = crate::product::chat_access::tests::with_calls(&state, calls);
        (state, memory, kept, own)
    }

    #[tokio::test]
    async fn spec_appright_018_an_app_calls_about_a_chat_it_may_use_and_no_other() {
        let gateway =
            with_an_app_given(PluginRight::VoiceChangeEverywhere, &[PluginRight::SessionsChange]).await;
        let (state, memory, kept, own) = with_voice_and_chats(&gateway).await;
        let (mut peer, _) = gateway.sign_in_to(state).await;
        let about = |chat: &str| json!({ "sessionId": chat });
        assert_eq!(
            code_asked(&mut peer, "none", "voice.startCall", about(OWN_CHAT)).await,
            "voice_key_missing"
        );
        *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
        let status = asked_of(&mut peer, "status", "voice.getStatus", json!({})).await;
        assert_eq!(status["payload"]["keySaved"], true, "{status}");
        let call = asked_of(&mut peer, "call", "voice.startCall", about(OWN_CHAT)).await;
        assert_eq!(call["payload"]["clientSecret"], "ek_route", "{call}");
        assert!(!format!("{status}{call}").contains("sk-never-answered"));
        assert_eq!(
            code_asked(&mut peer, "made", "voice.startCall", about(MADE_FOR_CHAT)).await,
            "answered"
        );
        let callers: Vec<_> = kept
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.caller.principal_id.clone())
            .collect();
        assert!(!callers.is_empty());
        assert!(callers.iter().all(|caller| *caller == own), "{callers:?}");

        let missing = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7cff";
        for (id, params, code) in [
            (
                "null-place",
                json!({ "place": null, "sessionId": OWN_CHAT }),
                "not_allowed",
            ),
            ("deleted", about(DELETED_CHAT), "session_not_found"),
            ("persons", about(PERSONS_CHAT), "session_not_found"),
            ("missing", about(missing), "session_not_found"),
            ("place", json!({ "place": "decisions" }), "not_allowed"),
        ] {
            assert_eq!(
                code_asked(&mut peer, id, "voice.startCall", params).await,
                code
            );
        }
        assert_eq!(kept.0.lock().unwrap().len(), callers.len());
        let journaled = gateway.journal.settled(7).await;
        assert_eq!(denials(&journaled), ["voice.startCall"; 6]);
        assert!(journaled.iter().any(|record| record.app.is_some() && record.target.as_deref() == Some(PERSONS_CHAT)));
    }

    #[tokio::test]
    async fn spec_appright_018_without_a_right_to_change_chats_no_call_is_about_one() {
        for also in [&[][..], &[PluginRight::SessionsReadEverywhere]] {
            let gateway = with_an_app_given(PluginRight::VoiceChangeEverywhere, also).await;
            let (state, memory, kept, _) = with_voice_and_chats(&gateway).await;
            *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
            let (mut peer, ready) = gateway.sign_in_to(state).await;
            let offered = ready["payload"]["methods"].to_string();
            assert!(offered.contains("voice.getStatus"), "{offered}");
            assert!(!offered.contains("voice.startCall"), "{offered}");
            for chat in [OWN_CHAT, MADE_FOR_CHAT] {
                let about = json!({ "sessionId": chat });
                assert_eq!(
                    code_asked(&mut peer, chat, "voice.startCall", about).await,
                    "not_allowed"
                );
            }
            assert!(kept.0.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn spec_appright_018_a_right_to_every_chat_calls_about_the_persons() {
        let gateway = with_an_app_given(
            PluginRight::VoiceChangeEverywhere,
            &[PluginRight::SessionsChangeEverywhere],
        )
        .await;
        let (state, memory, _, _) = with_voice_and_chats(&gateway).await;
        *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
        let (mut peer, _) = gateway.sign_in_to(state).await;
        for (chat, answer) in [
            (PERSONS_CHAT, "answered"),
            (OWN_CHAT, "answered"),
            (DELETED_CHAT, "session_not_found"),
        ] {
            let about = json!({ "sessionId": chat });
            assert_eq!(
                code_asked(&mut peer, chat, "voice.startCall", about).await,
                answer
            );
        }
    }

    #[tokio::test]
    async fn spec_appref_001_an_app_without_the_window_has_nothing_opened() {
        let gateway = with_an_app_that(PluginRight::SessionsChange).await;
        let state = that_opens_references(&gateway).await;
        let (mut peer, _) = gateway.sign_in_to(state).await;
        let refused = asked_of(
            &mut peer,
            "own",
            "window.show",
            json!({ "kind": "session", "sessionId": OWN_CHAT }),
        )
        .await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), ["window.show"]);
    }

    const PERSONS_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c11";
    const MADE_FOR_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c13";
    const DELETED_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c12";

    fn deleted_conversation(id: &str, owner: &str) -> crate::conversation::domain::Conversation {
        let deletion = crate::conversation::domain::ConversationDeletion::new(
            OrganizationId::new("organization").unwrap(),
            PrincipalId::new(owner).unwrap(),
            "panel".into(),
            "delete".into(),
            2,
        )
        .unwrap();
        owned_conversation(id, owner).deleted(deletion).unwrap()
    }

    async fn code_asked(peer: &mut TestPeer, id: &str, method: &str, params: Value) -> String {
        asked_of(peer, id, method, params).await["error"]["code"]
            .as_str()
            .unwrap_or("answered")
            .to_owned()
    }

    #[tokio::test]
    async fn spec_appchats_005_a_change_refused_to_an_app_is_journaled_and_a_read_is_not() {
        let gateway = with_an_app_that(PluginRight::SessionsChangeEverywhere).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let chat = json!({ "sessionId": PERSONS_CHAT });
        assert_eq!(
            code_asked(&mut peer, "read", "sessions.get", chat).await,
            "session_not_found"
        );
        let send = json!({
            "sessionId": PERSONS_CHAT, "requestId": "s1", "turnId": "s1", "text": "hello",
            "attachments": [], "files": []
        });
        assert_eq!(
            code_asked(&mut peer, "send", "sessions.send", send).await,
            "session_not_found"
        );
        let stop = json!({
            "sessionId": PERSONS_CHAT, "requestId": "x1", "turnId": "s1"
        });
        assert_eq!(
            code_asked(&mut peer, "stop", "turns.stop", stop).await,
            "session_not_found"
        );
        let fork = json!({
            "sessionId": "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c12",
            "sourceSessionId": PERSONS_CHAT, "requestId": "f1"
        });
        assert_eq!(
            code_asked(&mut peer, "fork", "sessions.fork", fork).await,
            "session_not_found"
        );
        let records = gateway.journal.settled(4).await;
        assert_eq!(
            denials(&records),
            ["sessions.fork", "sessions.send", "turns.stop"]
        );
        for record in records
            .iter()
            .filter(|record| record.event == SessionEvent::Denied)
        {
            let app = record.app.as_ref().unwrap();
            assert_eq!(app.acts_for.as_str(), "owner");
            assert_eq!(record.target.as_deref(), Some(PERSONS_CHAT));
        }
    }

    fn hooked(gateway: &Gateway) -> (ProductRouteState, std::path::PathBuf) {
        struct Now;
        impl nessa_auth::application::ports::Clock for Now {
            fn unix_milliseconds(&self) -> u64 {
                1
            }
        }
        let folder = gateway.folder.path().join("hooks");
        let hooks = nessa_gateway_machines::agents::infrastructure::NativeHooksPreferences::open(
            folder.clone(),
            Arc::new(Now),
        )
        .unwrap();
        struct RegistryCallerKinds(Arc<SignInStore>);
        impl nessa_gateway_machines::agents::application::CallerKindSource for RegistryCallerKinds {
            fn caller_kind(&self, principal_id: &str) -> &'static str {
                match self.0.principal_kind(principal_id) {
                    Ok(Some(nessa_auth::domain::PrincipalKind::Human)) => "person",
                    Ok(Some(nessa_auth::domain::PrincipalKind::Agent)) => "agent",
                    Ok(Some(nessa_auth::domain::PrincipalKind::Integration)) => "integration",
                    Ok(Some(nessa_auth::domain::PrincipalKind::Gateway)) => "gateway",
                    _ => "unknown",
                }
            }
        }
        let state = gateway.started_unchecked();
        let state = answering_agents(
            state,
            choosing(hooks),
            Arc::new(RegistryCallerKinds(gateway.registry.clone())),
        );
        (state, folder.join("audit").join("native-hooks"))
    }

    #[tokio::test]
    async fn spec_appright_011_an_app_that_sees_agents_changes_none() {
        let gateway = with_an_app_that(PluginRight::AgentsRead).await;
        let (state, audit) = hooked(&gateway);
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(
            ready["payload"]["methods"],
            json!(["connection.get", "agents.list", "agents.listDetails",
                "agents.follow", "agents.listRuntimes"])
        );
        for method in ["agents.listDetails", "agents.listRuntimes"] {
            assert_eq!(
                code_asked(&mut peer, method, method, json!({})).await,
                "answered"
            );
        }
        let on = json!({ "requestId": "h1", "agent": "claude", "enabled": true });
        assert_eq!(
            code_asked(&mut peer, "set", "agents.setNativeHooks", on).await,
            "not_allowed"
        );
        assert!(!audit.exists() || std::fs::read_dir(&audit).unwrap().next().is_none());
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), ["agents.setNativeHooks"]);
        let denied = records.last().unwrap();
        assert_eq!(denied.app.as_ref().unwrap().acts_for.as_str(), "owner");
        assert_eq!(denied.target.as_deref(), Some("claude"));
    }

    #[tokio::test]
    async fn spec_appright_011_an_app_that_changes_agents_is_recorded_as_itself() {
        let gateway = with_an_app_that(PluginRight::AgentsChangeEverywhere).await;
        let (state, audit) = hooked(&gateway);
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(ready["ok"], true, "{ready}");
        for method in ["agents.listDetails", "agents.setNativeHooks"] {
            assert!(
                ready["payload"]["methods"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(method)),
                "{ready}"
            );
        }
        assert_eq!(
            code_asked(&mut peer, "see", "agents.listDetails", json!({})).await,
            "answered"
        );
        let on = json!({ "requestId": "h1", "agent": "claude", "enabled": true });
        let set = asked_of(&mut peer, "set", "agents.setNativeHooks", on).await;
        assert_eq!(set["payload"]["enabled"], true, "{set}");
        let principal = local::AppStore::new(Arc::clone(&gateway.file))
            .app_principal_for(
                &OrganizationId::new("organization").unwrap(),
                &AudienceId::new("gateway").unwrap(),
                &ExtensionAppId::new("notes").unwrap(),
            )
            .unwrap();
        let initiators: Vec<Value> = std::fs::read_dir(audit)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
            .map(|path| {
                let record: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                record["initiator"].clone()
            })
            .collect();
        assert_eq!(initiators.len(), 2);
        for initiator in initiators {
            assert_eq!(initiator["kind"], "integration", "{initiator}");
            assert!(
                initiator.to_string().contains(principal.as_str()),
                "{initiator}"
            );
        }
    }

    #[tokio::test]
    async fn spec_appright_012_an_app_that_sees_its_project_sees_no_other_and_changes_none() {
        let gateway = with_an_app_that(PluginRight::ProjectsRead).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let state = crate::product::chat_access::tests::with_sessions_area(&board.state);
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let listed = asked_of(&mut peer, "list", "projects.list", json!({})).await;
        let channels = listed["payload"]["items"].as_array().unwrap();
        assert_eq!(channels.len(), 1, "{listed}");
        assert_eq!(channels[0]["projectId"], json!(board.own), "{listed}");
        for (id, project, answer) in [
            ("r1", &board.own, "answered"),
            ("r2", &board.another, "not_allowed"),
        ] {
            let rules = json!({ "projectId": project });
            assert_eq!(
                code_asked(&mut peer, id, "projects.listRules", rules).await,
                answer
            );
        }
        let on = json!({ "requestId": "c1", "projectId": board.own, "on": true });
        assert_eq!(
            code_asked(&mut peer, "c1", "projects.setCoordinator", on).await,
            "not_allowed"
        );
        let records = gateway.journal.settled(3).await;
        assert_eq!(
            denials(&records),
            ["projects.listRules", "projects.setCoordinator"]
        );
        let denied = records.last().unwrap();
        assert_eq!(denied.target.as_deref(), Some(board.own.as_str()));
    }

    #[tokio::test]
    async fn spec_appright_012_an_app_that_changes_all_projects_makes_one_for_its_person() {
        let gateway = with_an_app_that(PluginRight::ProjectsChangeEverywhere).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let on = json!({ "requestId": "c1", "projectId": board.another, "on": true });
        assert_eq!(
            code_asked(&mut peer, "c1", "projects.setCoordinator", on).await,
            "answered"
        );
        let new = json!({ "requestId": "n1", "name": "Made", "agent": "claude", "model": "test" });
        let made = asked_of(&mut peer, "n1", "projects.create", new.clone()).await;
        assert_eq!(made["ok"], true, "{made}");
        assert_eq!(
            made["payload"]["project"]["owner"],
            json!({ "kind": "person", "id": "owner" }),
            "{made}"
        );
        let listed = asked_of(&mut peer, "list", "projects.list", json!({})).await;
        assert!(
            listed["payload"]["items"].as_array().unwrap().len() >= 3,
            "{listed}"
        );
        let mut team = new.clone();
        team["requestId"] = json!("n2");
        team["owner"] = json!({ "kind": "group", "id": "team" });
        let mut tracked = new;
        tracked["requestId"] = json!("n3");
        tracked["issues"] = json!({ "kind": "github", "repository": "a/b" });
        let mut full = tracked.clone();
        full.as_object_mut().unwrap().remove("issues");
        full["requestId"] = json!("n4");
        full["approvalMode"] = json!("full");
        for (id, params) in [("n2", team), ("n3", tracked), ("n4", full)] {
            assert_eq!(
                code_asked(&mut peer, id, "projects.create", params).await,
                "not_allowed",
                "{id}"
            );
        }
        let missing = json!({ "requestId": "n5", "name": "Gone", "agent": "claude", "model": "test", "folder": "/no/such/folder" });
        assert_eq!(
            code_asked(&mut peer, "n5", "projects.create", missing).await,
            "project_folder_not_found"
        );
        let records = gateway.journal.settled(5).await;
        assert_eq!(denials(&records), ["projects.create"; 4]);
        let denied = records.last().unwrap();
        assert_eq!(denied.target.as_deref(), Some("/no/such/folder"));
    }

    #[tokio::test]
    async fn spec_appright_013_everything_offers_each_open_method_and_none_of_the_persons_own() {
        use crate::product::method_list::ProductMethod;
        let gateway = with_an_app_that(PluginRight::Everything).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        let served = crate::product::chat_access::tests::with_sessions_area(&board.state);
        let waiting = served.methods_not_set_up();
        let open: Vec<_> = ProductMethod::ALL
            .iter()
            .filter(|method| method.right().is_some() || method.every_caller())
            .map(|method| method.as_str())
            .filter(|method| !waiting.contains(method))
            .collect();
        assert_eq!(ready["payload"]["methods"], json!(open), "{ready}");
        assert_eq!(
            code_asked(&mut peer, "l", "projects.list", json!({})).await,
            "answered"
        );
        for method in [
            "credentials.list",
            "plugins.setPermission",
            "agentAccounts.list",
            "reviews.answer",
        ] {
            assert_eq!(
                code_asked(&mut peer, method, method, json!({})).await,
                "not_allowed",
                "{method}"
            );
        }
    }

    #[tokio::test]
    async fn spec_appchats_004_a_permission_turned_off_ends_a_session_at_its_next_call() {
        let gateway = with_an_app_that(PluginRight::SessionsChangeEverywhere).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        for (id, method) in [("l1", "sessions.list"), ("o1", "sessions.listAll")] {
            assert_eq!(
                code_asked(&mut peer, id, method, json!({})).await,
                "answered"
            );
        }
        gateway.turn_off();
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": "o2", "method": "sessions.listAll", "params": {} })
                    .to_string()
                    .into(),
            )))
            .unwrap();
        assert_eq!(closed_for(peer.message().await), "credential_revoked");
    }

    #[tokio::test]
    async fn spec_plugin_006_an_issue_call_of_an_app_with_no_project_is_journaled() {
        let gateway = with_an_app_that(PluginRight::IssuesChange).await;
        let state = with_work_areas(gateway.started_unchecked());
        let (mut peer, _) = gateway.sign_in_to(state).await;
        assert_eq!(
            code_asked(&mut peer, "list", "issues.list", json!({})).await,
            "not_allowed"
        );
        drop(peer);
        let records = gateway.journal.settled(3).await;
        assert_eq!(denials(&records), ["issues.list"]);
    }

    struct PolicyLostMeanwhile {
        unreadable: Unreadable,
        area: IssuesArea,
    }

    #[async_trait::async_trait]
    impl Handle<IssuesGet> for PolicyLostMeanwhile {
        async fn handle(
            &self,
            caller: &Caller,
            params: IssuesGetParams,
        ) -> Result<IssuesGetResult, Refused<IssuesGetError>> {
            self.unreadable
                .store(true, std::sync::atomic::Ordering::SeqCst);
            Handle::<IssuesGet>::handle(&self.area, caller, params).await
        }
    }

    #[tokio::test]
    async fn spec_plugin_006_an_issue_call_policy_cannot_answer_is_not_a_refusal() {
        let gateway = with_an_app_that(PluginRight::IssuesChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let cut_off = PolicyLostMeanwhile {
            unreadable: gateway.unreadable.clone(),
            area: issues_area(&board.state),
        };
        let state = board
            .state
            .with_only_area(Routes::new().on::<IssuesGet, _>(&Arc::new(cut_off)));
        let (mut peer, _) = gateway.sign_in_to(state).await;
        assert_eq!(
            code_asked(
                &mut peer,
                "read",
                "issues.get",
                json!({ "issueId": board.in_own })
            )
            .await,
            "unavailable"
        );
        drop(peer);
        let records = gateway.journal.settled(2).await;
        assert!(denials(&records).is_empty(), "{records:?}");
    }

    async fn placed(board: &Board, project: &str) -> String {
        use crate::conversation::domain::ChannelId;
        use nessa_session_view::domain::ConversationId;
        let chat = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        board
            .channels
            .place(&chat, &ChannelId::new(project).unwrap())
            .await
            .unwrap();
        chat.to_string()
    }

    async fn tab_asked(peer: &mut TestPeer, params: Value) -> Value {
        asked_of(peer, "tab", "window.openTab", params).await
    }

    fn page() -> Value {
        json!({ "kind": "page", "url": "https://example.com/" })
    }

    fn chat(id: &str) -> Value {
        json!({ "kind": "session", "sessionId": id })
    }

    fn artifact(chat: &str) -> Value {
        json!({ "kind": "artifact", "sessionId": chat, "artifactId": "a".repeat(32) })
    }

    fn view() -> Value {
        json!({ "kind": "view", "at": "experiment/1", "title": "Faster start" })
    }

    #[tokio::test]
    async fn spec_apptab_001_an_app_with_tabs_opens_a_page_and_its_own_projects_chat() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let own = placed(&board, &board.own).await;
        let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        for params in [page(), chat(&own), artifact(&own), view()] {
            let answered = tab_asked(&mut peer, params).await;
            assert_eq!(
                answered["payload"],
                json!({ "opens": ["page", "session", "artifact", "view", "browser", "terminal", "artifacts"] }),
                "{answered}"
            );
        }
    }

    #[tokio::test]
    async fn spec_apptab_001_only_an_app_that_may_change_chats_opens_their_list_or_a_new_one() {
        let bare = |kind: &str| json!({ "kind": kind });
        for (also, says) in [
            (&[][..], "not_allowed"),
            (&[PluginRight::SessionsChange][..], "answered"),
        ] {
            let gateway = with_an_app_given(PluginRight::WindowChange, also).await;
            let board = with_a_board(&gateway, gateway.started_unchecked()).await;
            let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
            for (kind, told) in [
                ("terminal", "answered"),
                ("browser", "answered"),
                ("artifacts", "answered"),
                ("sessions", says),
                ("newSession", says),
            ] {
                let code = code_asked(&mut peer, "tab", "window.openTab", bare(kind)).await;
                assert_eq!(code, told, "{kind} {also:?}");
            }
        }
    }

    #[tokio::test]
    async fn spec_apptab_001_another_projects_chat_and_a_missing_one_are_refused_alike() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let other = placed(&board, &board.another).await;
        let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
        let missing = uuid::Uuid::new_v4().to_string();
        let mut refused = Vec::new();
        for params in [
            chat(&other),
            chat(&missing),
            artifact(&other),
            artifact(&missing),
        ] {
            let mut answered = tab_asked(&mut peer, params).await;
            assert_eq!(
                answered["error"]["code"], "plugin_tab_not_its_own",
                "{answered}"
            );
            answered["id"] = Value::Null;
            refused.push(answered);
        }
        assert!(refused.iter().all(|answered| *answered == refused[0]));
        let records = gateway.journal.settled(5).await;
        assert_eq!(denials(&records), ["window.openTab"; 4]);
    }

    #[tokio::test]
    async fn spec_apptab_001_an_app_without_tabs_is_told_they_are_off() {
        let gateway = with_an_app_that(PluginRight::IssuesChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let own = placed(&board, &board.own).await;
        let other = placed(&board, &board.another).await;
        let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
        for params in [page(), chat(&own), chat(&other), artifact(&own), view()] {
            let answered = tab_asked(&mut peer, params).await;
            assert_eq!(answered["error"]["code"], "plugin_tabs_off", "{answered}");
        }
    }

    #[tokio::test]
    async fn spec_apptab_001_an_ask_that_names_no_tab_is_invalid() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let own = placed(&board, &board.own).await;
        let (mut peer, _) = gateway.sign_in_to(board.state.clone()).await;
        for params in [
            json!({}),
            json!({ "kind": "settings" }),
            json!({ "kind": "terminal", "sessionId": own }),
            json!({ "kind": "browser", "url": "https://example.com/" }),
            json!({ "kind": "newSession", "title": "One" }),
            json!({ "kind": "page" }),
            json!({ "kind": "page", "url": "file:///etc/passwd" }),
            json!({ "kind": "page", "url": "javascript:alert(1)" }),
            json!({ "kind": "page", "url": "https://ada:secret@example.com/" }),
            json!({ "kind": "page", "url": format!("https://example.com/{}", "a".repeat(8_192)) }),
            json!({ "kind": "page", "url": "https://example.com/", "sessionId": own }),
            json!({ "kind": "session", "sessionId": "not-a-chat" }),
            json!({ "kind": "session", "sessionId": own, "artifactId": "a".repeat(32) }),
            json!({ "kind": "artifact", "sessionId": own }),
            json!({ "kind": "view", "at": "one" }),
            json!({ "kind": "view", "at": "", "title": "One" }),
            json!({ "kind": "view", "at": "a".repeat(513), "title": "One" }),
            json!({ "kind": "view", "at": "one", "title": "a".repeat(201) }),
            json!({ "kind": "view", "at": "one", "title": " One" }),
            json!({ "kind": "view", "at": "one", "title": "One\nTwo" }),
            json!({ "kind": "view", "at": "one", "title": "One\u{202e}Two" }),
            json!({ "kind": "view", "at": "one", "title": "One", "sessionId": own }),
            json!({ "kind": "page", "url": "https://example.com/", "title": "One" }),
            json!({ "kind": "artifact", "artifactId": "a".repeat(32) }),
            json!({ "kind": "artifact", "sessionId": own, "artifactId": "plan.md" }),
            json!({ "kind": "page", "url": "https://example.com/", "front": true }),
        ] {
            let answered = tab_asked(&mut peer, params.clone()).await;
            assert_eq!(answered["error"]["code"], "invalid_request", "{params}");
        }
    }

    #[tokio::test]
    async fn spec_apptab_001_a_chat_that_cannot_be_looked_up_is_not_called_another_projects() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let (mut peer, _) = gateway.sign_in_to(gateway.started_unchecked()).await;
        let answered = tab_asked(&mut peer, chat(&uuid::Uuid::new_v4().to_string())).await;
        assert_eq!(answered["error"]["code"], "busy", "{answered}");
        let answered = tab_asked(&mut peer, page()).await;
        assert_eq!(
            answered["payload"],
            json!({ "opens": ["page", "session", "artifact", "view", "browser", "terminal", "artifacts"] }),
            "{answered}"
        );
    }

    #[tokio::test]
    async fn spec_apptab_001_a_persons_session_opens_no_apps_tab() {
        let (state, session, _kept, _folder) = owner(
            &nessa_types::permissions::work_and(&[]),
            MembershipRole::Admin,
        )
        .await;
        let refused = dispatch(&state, &session, with("one", "window.openTab", page())).await;
        assert_eq!(code_of(refused), "not_allowed");
    }

    use super::super::sessions_area::{stop, Handler, SessionsArea, STOP};

    async fn app_on_an_area(
        may: PluginRight,
        does: Handler,
    ) -> (Gateway, Board, Arc<SessionsArea>, TestPeer) {
        let gateway = with_an_app_that(may).await;
        let mut board = with_a_board(&gateway, gateway.started_unchecked()).await;
        let (area, routes) = SessionsArea::routes(does);
        board.state = board.state.with_only_area(routes);
        let (peer, ready) = gateway.sign_in_to(board.state.clone()).await;
        assert_eq!(ready["ok"], true, "{ready}");
        (gateway, board, area, peer)
    }

    #[tokio::test]
    async fn spec_gwcall_014_an_app_comes_in_with_its_right() {
        let (gateway, board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
        let done = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
        assert_eq!(done["payload"]["stage"], "accepted", "{done}");
        assert_eq!(
            area.reached_by(),
            [nessa_gateway_frame::AdmittedAs::App {
                app: ExtensionAppId::new("notes").unwrap(),
                person: PrincipalId::new("owner").unwrap(),
                project: Some(board.own.clone()),
            }]
        );
        assert!(denials(&gateway.journal.settled(1).await).is_empty());
    }

    #[tokio::test]
    async fn spec_gwcall_014_an_app_without_the_right() {
        let (gateway, _board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsRead, Handler::Answers).await;
        let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
        assert_eq!(refused["error"]["applied"], "no", "{refused}");
        assert!(area.reached_by().is_empty());
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), [STOP]);
        let denied = records.last().unwrap();
        let target = denied.target.as_deref();
        assert_eq!(target, Some(OWN_CHAT));
    }

    #[tokio::test]
    async fn spec_gwcall_014_what_a_handler_refuses_an_app_is_journaled_once() {
        let (gateway, _board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Forbids).await;
        let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
        assert_eq!(area.reached_by().len(), 1);
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), [STOP]);
        let denied = records.last().unwrap();
        assert_eq!(
            denied.target.as_deref(),
            Some(OWN_CHAT)
        );
    }

    #[tokio::test]
    async fn spec_gwcall_014_a_blocked_app_ends_before_the_handler() {
        let (gateway, _board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
        gateway.rule("b1", true);
        peer.input
            .send(Ok(Message::Text(
                json!({
                    "type": "req", "id": "one", "method": STOP, "params": stop(OWN_CHAT)
                })
                .to_string()
                .into(),
            )))
            .unwrap();
        assert_eq!(closed_for(peer.message().await), "authorization_lost");
        assert!(area.reached_by().is_empty());
        let records = gateway.journal.settled(3).await;
        assert_eq!(denials(&records), [STOP]);
    }

    #[tokio::test]
    async fn spec_gwcall_014_a_handler_that_breaks_leaves_the_app_connected() {
        let (_gateway, _board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Breaks).await;
        for id in ["one", "two"] {
            let broke = asked_of(&mut peer, id, STOP, stop(OWN_CHAT)).await;
            assert_eq!(broke["error"]["code"], "internal_error", "{broke}");
            assert_eq!(broke["error"]["applied"], "unknown", "{broke}");
        }
        assert_eq!(area.reached_by().len(), 2);
    }

    #[tokio::test]
    async fn spec_gwcall_014_a_full_lane_refuses_an_app() {
        let (gateway, board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
        let controls = board.state.admission.controls().clone();
        let every = u32::try_from(controls.available_permits()).unwrap();
        let _taken = controls.acquire_many_owned(every).await.unwrap();
        let refused = asked_of(&mut peer, "one", STOP, stop(OWN_CHAT)).await;
        assert_eq!(refused["error"]["code"], "busy", "{refused}");
        assert!(area.reached_by().is_empty());
        assert!(denials(&gateway.journal.settled(1).await).is_empty());
    }

    #[tokio::test]
    async fn spec_gwcall_014_an_app_whose_access_cannot_be_read() {
        let (gateway, _board, area, mut peer) =
            app_on_an_area(PluginRight::SessionsChange, Handler::Answers).await;
        gateway
            .unreadable
            .store(true, std::sync::atomic::Ordering::SeqCst);
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": "one", "method": STOP, "params": stop(OWN_CHAT) })
                    .to_string()
                    .into(),
            )))
            .unwrap();
        assert_eq!(closed_for(peer.message().await), "temporary_unavailable");
        assert!(area.reached_by().is_empty());
        assert!(denials(&gateway.journal.settled(2).await).is_empty());
    }

    #[tokio::test]
    async fn spec_appright_001_a_quiet_apps_question_is_answered_and_not_journaled() {
        let gateway = with_an_app_that(PluginRight::IssuesRead).await;
        let (mut peer, ready) = gateway.sign_in().await;
        assert_eq!(ready["ok"], true, "{ready}");
        for id in ["first", "second"] {
            let alive = asked_of(&mut peer, id, "connection.get", json!({})).await;
            assert_eq!(alive["payload"], ready["payload"], "{alive}");
        }
        let more = json!({ "sessionId": OWN_CHAT });
        let refused = asked_of(&mut peer, "more", "connection.get", more).await;
        assert_eq!(refused["error"]["code"], "invalid_request", "{refused}");
        let refused = asked_of(&mut peer, "denied", "connection.refresh", json!({})).await;
        assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
        let records = gateway.journal.settled(2).await;
        assert_eq!(denials(&records), ["connection.refresh"]);
    }

    struct NeverDone(tokio::sync::Notify);

    #[async_trait::async_trait]
    impl Handle<nessa_contract_desk::methods::WindowShow> for NeverDone {
        async fn handle(
            &self,
            _: &Caller,
            _: WindowShowParams,
        ) -> Result<WindowShowResult, Refused<nessa_contract_desk::methods::WindowShowError>>
        {
            self.0.notify_one();
            std::future::pending().await
        }
    }

    #[tokio::test]
    async fn spec_appright_001_an_apps_question_is_answered_while_a_call_runs() {
        let gateway = with_an_app_that(PluginRight::WindowChange).await;
        let slow = Arc::new(NeverDone(tokio::sync::Notify::new()));
        let state = gateway.started_unchecked().with_areas(
            Routes::new().on::<nessa_contract_desk::methods::WindowShow, _>(&slow),
        );
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let params = json!({ "kind": "session", "sessionId": OWN_CHAT });
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": "slow", "method": "window.show", "params": params })
                    .to_string()
                    .into(),
            )))
            .unwrap();
        slow.0.notified().await;
        let alive = asked_of(&mut peer, "alive", "connection.get", json!({})).await;
        assert_eq!(alive["ok"], true, "{alive}");
    }

    mod following {
        include!("installed_apps/following.rs");
    }

    mod managed_work {
        include!("installed_apps/managed_work.rs");
    }

    mod answers {
        include!("installed_apps/answers.rs");
    }
}
