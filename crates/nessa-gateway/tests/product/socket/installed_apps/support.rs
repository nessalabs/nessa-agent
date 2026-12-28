use super::super::*;
use nessa_gateway_frame::testing::StandInConnection;
use nessa_gateway_frame::{ConnectionIds, OnConnection, OnConnections, UntilItEnds};
use nessa_gateway_work::installed_apps::{
    catalogue_fits, listing_fits, AppChats, CedarAppVersionPolicy, HeldTransfers,
    InstalledAppsArea, ProjectDefaults, ServiceAppConversations, ServiceProjects,
    ServiceTrustedApps, SqliteAppStore, StartsWith, TrustedApps, TrustedAppsArea,
};
use nessa_installed_apps::application::{
    AppsAudit, AppsRecord, AuditUnavailable, InstalledApps,
};

#[derive(Default)]
pub(super) struct Kept(pub(super) Mutex<Vec<AppsRecord>>, pub(super) std::sync::atomic::AtomicBool);

impl AppsAudit for Kept {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

pub(super) fn apps() -> (tempfile::TempDir, Arc<InstalledApps>, Arc<Kept>) {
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

pub(super) fn with(id: &str, method: &str, params: Value) -> RequestFrame {
    let mut frame = request(id, method);
    frame.params = params;
    frame
}

pub(super) fn payload(message: OutgoingMessage) -> Value {
    let OutgoingMessage::Response(response) = message else {
        panic!("response expected");
    };
    assert!(response.ok, "{:?}", response.error);
    response.payload.unwrap()
}

pub(super) struct NoAgent;

impl ProjectDefaults for NoAgent {
    fn now(&self) -> Option<StartsWith> {
        None
    }
}

pub(crate) fn with_apps_area(state: ProductRouteState) -> ProductRouteState {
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

pub(super) struct Window {
    pub(super) without_apps: ProductRouteState,
    pub(super) state: ProductRouteState,
    pub(super) ids: Arc<ConnectionIds>,
    pub(super) id: ConnectionId,
    _open: UntilItEnds,
}

impl Window {
    pub(super) fn on(without_apps: ProductRouteState, ids: Arc<ConnectionIds>) -> Self {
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

    pub(super) fn another(&self) -> Self {
        Self::on(self.without_apps.clone(), self.ids.clone())
    }
}

pub(super) fn connected(state: ProductRouteState) -> Window {
    Window::on(state, Arc::default())
}

pub(super) async fn dispatch(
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

pub(super) async fn owner(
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

pub(super) async fn sent(state: &Window, session: &AuthenticatedSession, bytes: &[u8]) -> String {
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

pub(super) async fn read_back(state: &Window, session: &AuthenticatedSession, transfer: &Value) -> Value {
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
