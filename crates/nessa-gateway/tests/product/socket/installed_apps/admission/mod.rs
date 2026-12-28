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

fn calls_kept(records: &[SessionRecord]) -> Vec<(SessionEvent, String)> {
    let calls = records.iter().filter(|record| record.app.is_some());
    calls
        .map(|record| (record.event, record.method.clone().unwrap()))
        .collect()
}

const PERSONS_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c11";
const MADE_FOR_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c13";
const DELETED_CHAT: &str = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c12";

async fn code_asked(peer: &mut TestPeer, id: &str, method: &str, params: Value) -> String {
    asked_of(peer, id, method, params).await["error"]["code"]
        .as_str()
        .unwrap_or("answered")
        .to_owned()
}

#[cfg(unix)]
mod boxes_stand_in;
mod core;
mod gateway_calls;
mod lent_tools;
mod rights;
mod tabs;

#[path = "../following.rs"]
mod following;
#[path = "../managed_work.rs"]
mod managed_work;
#[path = "../answers.rs"]
mod answers;
