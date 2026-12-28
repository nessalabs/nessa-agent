use super::*;
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_agent_engine::handles::Phase;
use nessa_agent_ports::agent_execution::commands::MutationFailure;
use nessa_auth_ports::{
    application::{
        app_credential::{AppReach, AppReaches, AppRights},
        ports::AccessError,
    },
    domain::OrganizationId,
};
use nessa_types::{app_identity::ExtensionAppId, app_rights::PluginRight};

const APP: &str = "app:person:notes";

enum Credential {
    Live(AppRights),
    Gone,
    Unreadable,
}

struct Credentials(Mutex<Credential>);

impl crate::application::AppHoldings for Credentials {
    fn holds<'a>(
        &'a self,
        app: &'a PrincipalId,
    ) -> crate::application::ConversationFuture<'a, Vec<PluginRight>> {
        assert_eq!(app.as_str(), APP);
        let held = match &*self.0.lock().unwrap() {
            Credential::Live(capabilities) => Ok(capabilities.iter().collect()),
            Credential::Gone => Ok(Vec::new()),
            Credential::Unreadable => Err(ConversationError::Unavailable),
        };
        Box::pin(async move { held })
    }
    fn project_of<'a>(
        &'a self,
        _: &'a PrincipalId,
    ) -> crate::application::ConversationFuture<'a, Option<ChannelId>> {
        Box::pin(async { Ok(None) })
    }
}

impl AppReaches for Credentials {
    fn reach(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
        _: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        let Some(app) = principal.as_str().strip_prefix("app:person:") else {
            return Ok(None);
        };
        match &*self.0.lock().unwrap() {
            Credential::Live(rights) => Ok(Some(AppReach {
                app: ExtensionAppId::new(app).unwrap(),
                acts_for: PrincipalId::new("person").unwrap(),
                rights: rights.clone(),
            })),
            Credential::Gone => Ok(None),
            Credential::Unreadable => Err(AccessError::Unavailable),
        }
    }
}

fn policy(credentials: &Arc<Credentials>) -> Arc<CedarConversationAccessPolicy> {
    Arc::new(
        CedarConversationAccessPolicy::new()
            .unwrap()
            .with_apps(credentials.clone()),
    )
}

struct AcceptingToolAudit;

impl crate::application::AgentToolAudit for AcceptingToolAudit {
    fn record(
        &self,
        _: crate::application::AgentToolAuditRecord,
    ) -> crate::application::ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct Chats {
    fixture: Fixture,
    credentials: Arc<Credentials>,
}

impl Chats {
    fn with(allowed: PluginRight) -> Self {
        Self::with_wiring(allowed, |_, _, _| {})
    }

    fn with_wiring(
        allowed: PluginRight,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let credentials = Arc::new(Credentials(Mutex::new(Credential::Live(AppRights::new(
            allowed,
            &[],
        )))));
        let fixture = Fixture::built_with_wiring(
            crate::conversation_test_support::claude_erasers(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            policy(&credentials),
            |root, metadata, wiring| {
                wiring.app_reaches = Some(credentials.clone());
                wiring.app_holdings = Some(credentials.clone());
                configure(root, metadata, wiring);
            },
        );
        Self {
            fixture,
            credentials,
        }
    }

    async fn restarted(self) -> Self {
        self.restarted_with_wiring(|_, _, _| {}).await
    }

    async fn restarted_with_wiring(
        self,
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        self.fixture.service.shutdown().await.unwrap();
        let credentials = self.credentials.clone();
        let fixture = self.fixture.restarted_under_with_wiring(
            policy(&self.credentials),
            |root, metadata, wiring| {
                wiring.app_reaches = Some(credentials.clone());
                wiring.app_holdings = Some(credentials);
                configure(root, metadata, wiring);
            },
        );
        Self {
            fixture,
            credentials: self.credentials,
        }
    }

    fn now(&self, credential: Credential) {
        *self.credentials.0.lock().unwrap() = credential;
    }

    async fn started(
        &self,
        who: &str,
        channel: Option<&Channel>,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationId, ConversationError> {
        let id = new_id();
        self.fixture
            .service
            .create(
                id.clone(),
                caller(who, "create"),
                RequestedConversation {
                    channel: channel.map(|channel| channel.id().clone()),
                    approval_mode: Some(mode),
                    ..RequestedConversation::default()
                },
            )
            .await
            .map(|_| id)
    }

    async fn project_of(&self, app: &str) -> Channel {
        self.fixture
            .service
            .create_channel(
                caller("person", app),
                caller("person", app).owner(),
                app.into(),
                ChannelRequest {
                    made_for: Some(PrincipalId::new(app).unwrap()),
                    ..request(None)
                },
            )
            .await
            .unwrap()
    }

    async fn gives_to_a_team(&self, id: &ConversationId) {
        use crate::application::{ConversationRepository, OwnerTransfer};
        use nessa_auth_ports::{
            application::owner_moves::OwnerMoves,
            domain::{GroupId, Owner, OwnerRef},
        };
        let person = caller("person", "give");
        let team = OwnerRef::Group(GroupId::new("team").unwrap());
        let transfer = OwnerTransfer {
            from: person.owner(),
            to: Owner::new(person.organization_id.clone(), team),
            initiator: person.principal_id,
            surface: "panel".into(),
            action: "give".into(),
            at_ms: 5,
        };
        let moving = OwnerMoves::default().moving().await;
        let moved = self.fixture.metadata.transfer(id, &transfer, &moving);
        assert!(moved.await.unwrap());
    }

    async fn persons(&self, mode: ConversationApprovalMode) -> ConversationId {
        self.started("person", None, mode).await.unwrap()
    }

    async fn sends(&self, id: &ConversationId, turn: &str) -> Result<(), ConversationError> {
        self.says(APP, id, turn).await
    }

    async fn says(
        &self,
        who: &str,
        id: &ConversationId,
        turn: &str,
    ) -> Result<(), ConversationError> {
        self.says_as(who, id, turn, SubmissionMode::Queue).await
    }

    async fn says_as(
        &self,
        who: &str,
        id: &ConversationId,
        turn: &str,
        mode: SubmissionMode,
    ) -> Result<(), ConversationError> {
        self.fixture
            .service
            .submit_command(
                self.fixture.service.commands().unwrap(),
                id.clone(),
                caller(who, turn),
                nessa_agent_domain::agent_execution::executions::Initiation::owner(),
                who == "person",
                turn.to_owned(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "hello".into(),
                    ..SubmittedMessage::default()
                },
                mode,
            )
            .await
            .map(|_| ())
            .map_err(|failure| match failure {
                MutationFailure::Target(error) => error,
                _ => ConversationError::Unavailable,
            })
    }

    async fn persons_said(&self, mode: ConversationApprovalMode) -> ConversationId {
        let id = self.persons(mode).await;
        self.says("person", &id, "mine").await.unwrap();
        id
    }

    async fn forks(&self, source: &ConversationId) -> Option<ConversationId> {
        let fork = new_id();
        self.fixture
            .service
            .fork(
                self.fixture.service.commands().unwrap(),
                fork.clone(),
                caller(APP, "fork"),
                source.clone(),
                None,
                false,
            )
            .await
            .ok()
            .map(|_| fork)
    }

    async fn stops(&self, id: &ConversationId, turn: &str) -> bool {
        self.fixture
            .service
            .stop_command(
                self.fixture.service.commands().unwrap(),
                id.clone(),
                caller(APP, "stop"),
                turn.into(),
            )
            .await
            .is_ok()
    }

    async fn reads(&self, id: &ConversationId) -> bool {
        self.fixture
            .service
            .read(id.clone(), caller(APP, "read"))
            .await
            .is_ok()
    }

    async fn listed(&self) -> Vec<String> {
        self.fixture
            .service
            .list(caller(APP, "list"), false)
            .await
            .unwrap()
            .conversations
            .into_iter()
            .map(|entry| entry.conversation_id)
            .collect()
    }

    async fn record(&self, id: &ConversationId) -> crate::domain::Conversation {
        crate::application::ConversationRepository::load(self.fixture.metadata.as_ref(), id)
            .await
            .unwrap()
            .unwrap()
    }
}

#[tokio::test]
async fn spec_appchats_002_an_app_that_reads_others_lists_and_reads_its_persons_chats() {
    for allowed in [
        PluginRight::SessionsReadEverywhere,
        PluginRight::SessionsChangeEverywhere,
    ] {
        let chats = Chats::with(allowed);
        let id = chats.persons_said(ConversationApprovalMode::Auto).await;
        assert_eq!(chats.listed().await, [id.to_string()]);
        assert!(chats.reads(&id).await);
    }
}

#[tokio::test]
async fn spec_appchats_002_an_app_without_either_permission_reaches_only_its_own() {
    let chats = Chats::with(PluginRight::SessionsRead);
    let persons = chats.persons(ConversationApprovalMode::Auto).await;
    let own = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.sends(&own, "say").await.unwrap();
    assert_eq!(chats.listed().await, [own.to_string()]);
    assert!(!chats.reads(&persons).await);
    assert!(matches!(
        chats.sends(&persons, "other").await,
        Err(ConversationError::NotFound)
    ));
}

#[tokio::test]
async fn spec_appright_003_an_app_forks_its_own_chats_with_the_right_to_change_them() {
    let chats = Chats::with(PluginRight::SessionsChange);
    let own = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.sends(&own, "say").await.unwrap();
    let persons = chats.persons_said(ConversationApprovalMode::Auto).await;
    let fork = chats.forks(&own).await.unwrap();
    assert!(chats.reads(&fork).await);
    assert!(chats.forks(&persons).await.is_none());
}

#[tokio::test]
async fn spec_plugin_016_an_app_lists_the_chats_in_its_own_project_and_no_other() {
    let auto = ConversationApprovalMode::Auto;
    for allowed in [
        PluginRight::SessionsRead,
        PluginRight::SessionsChangeEverywhere,
    ] {
        let chats = Chats::with(allowed);
        let project = chats.project_of(APP).await;
        let other = chats.project_of("app:person:other").await;
        let mut own = Vec::new();
        for (who, channel) in [
            (APP, Some(&project)),
            ("person", Some(&project)),
            (APP, None),
        ] {
            let id = chats.started(who, channel, auto).await.unwrap();
            chats.says(who, &id, &id.to_string()).await.unwrap();
            own.push(id.to_string());
        }
        for channel in [Some(&other), None] {
            let id = chats.started("person", channel, auto).await.unwrap();
            chats.says("person", &id, &id.to_string()).await.unwrap();
            if allowed == PluginRight::SessionsChangeEverywhere {
                own.push(id.to_string());
            }
        }
        let mut listed = chats.listed().await;
        listed.sort();
        own.sort();
        assert_eq!(listed, own);
    }
}

#[tokio::test]
async fn spec_appchats_002_another_persons_chat_is_not_there_for_an_app() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let others = chats
        .started("someone", None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(chats.listed().await.is_empty());
    assert!(!chats.reads(&others).await);
    assert!(matches!(
        chats.sends(&others, "say").await,
        Err(ConversationError::NotFound)
    ));
    assert!(chats.forks(&others).await.is_none());
}

#[tokio::test]
async fn spec_appchats_002_a_deleted_chat_is_refused_to_an_app() {
    for allowed in [
        PluginRight::SessionsReadEverywhere,
        PluginRight::SessionsChangeEverywhere,
    ] {
        let chats = Chats::with(allowed);
        let id = chats.persons_said(ConversationApprovalMode::Auto).await;
        chats
            .fixture
            .service
            .delete(id.clone(), caller("person", "delete"))
            .await
            .unwrap();
        assert!(chats.listed().await.is_empty());
        assert!(!chats.reads(&id).await);
        assert!(chats.sends(&id, "say").await.is_err());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_an_app_with_all_chats_sends_to_and_stops_a_persons_chat() {
    for mode in [
        ConversationApprovalMode::Ask,
        ConversationApprovalMode::Full,
    ] {
        let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
        let id = chats.persons(mode).await;
        chats.sends(&id, "say").await.unwrap();
        assert!(chats.stops(&id, "say").await, "{mode:?}");
        assert_eq!(chats.record(&id).await.approval_mode(), mode);
    }
}

#[tokio::test]
async fn spec_answer_006_an_app_follows_its_own_chats_and_hears_nothing_of_others() {
    use crate::application::{Catalogue, ChangePage, ListChange, ListScope, Reader};
    let auto = ConversationApprovalMode::Auto;
    for (right, others) in [
        (PluginRight::SessionsRead, false),
        (PluginRight::SessionsReadEverywhere, true),
    ] {
        let chats = Chats::with(right);
        let service = &chats.fixture.service;
        let project = chats.project_of(APP).await;
        let own = chats.started(APP, Some(&project), auto).await.unwrap();
        chats.says("person", &own, "own").await.unwrap();
        let team = chats.started(APP, Some(&project), auto).await.unwrap();
        chats.says("person", &team, "team").await.unwrap();
        chats.gives_to_a_team(&team).await;
        let persons = chats.persons_said(auto).await;
        let who = caller(APP, "follow");
        let app = who.principal_id.clone();
        let told = || async {
            let scope = ListScope {
                reader: &Reader::Owner,
                owner: &app,
                policy: None,
            };
            let catalogues = service.reached_catalogues(&who, who.owner()).await.unwrap();
            let whole = |one: &&Catalogue| one.only_of_app.is_none();
            assert_eq!(catalogues.len(), 3);
            assert_eq!(catalogues.iter().filter(whole).count(), 1 + others as usize);
            let mut told = Vec::new();
            for catalogue in &catalogues {
                let page = ChangePage {
                    since: 0,
                    after: None,
                    limit: 64,
                };
                let page = service.list_changes(who.clone(), false, &scope, catalogue, page);
                told.extend(
                    page.await
                        .unwrap()
                        .rows
                        .into_iter()
                        .map(|(_, change)| change),
                );
            }
            let listed = |id: &ConversationId| {
                let id = id.to_string();
                told.iter().find_map(|change| match change {
                    ListChange::Listed(entry) if entry.conversation_id == id => Some(true),
                    ListChange::Removed(left) if *left == id => Some(false),
                    _ => None,
                })
            };
            (listed(&own), listed(&team), listed(&persons))
        };
        assert_eq!(
            told().await,
            (Some(true), Some(true), others.then_some(true))
        );
        let ids = [own.clone(), team.clone(), persons.clone()];
        let scope = ListScope {
            reader: &Reader::Owner,
            owner: &app,
            policy: None,
        };
        let rows = service.listed_rows(who.clone(), false, &scope, &ids);
        assert_eq!(rows.await.unwrap().len(), if others { 3 } else { 2 });
        for id in [own.clone(), persons.clone()] {
            let away = service.archive(id, caller("person", "archive"), true);
            away.await.unwrap();
        }
        assert_eq!(
            told().await,
            (Some(false), Some(true), others.then_some(false))
        );
    }
}

#[tokio::test]
async fn spec_answer_006_an_app_chooses_the_model_only_of_chats_it_may_change() {
    let auto = ConversationApprovalMode::Auto;
    for (right, others) in [
        (PluginRight::SessionsChange, false),
        (PluginRight::SessionsChangeEverywhere, true),
    ] {
        let chats = Chats::with(right);
        let own = chats.started(APP, None, auto).await.unwrap();
        let persons = chats.persons(auto).await;
        for (id, may) in [(own, true), (persons, others)] {
            let model = ConversationModelId::new("another").unwrap();
            let service = &chats.fixture.service;
            let chosen = service.set_model(id, caller(APP, "model"), None, model);
            let refused = matches!(
                chosen.await,
                Err(ConversationError::NotFound | ConversationError::ProfileNotUsable)
            );
            assert_eq!(refused, !may, "{right:?}");
        }
    }
}

#[tokio::test]
async fn spec_appchats_003_an_app_with_all_chats_starts_the_persons_own_chats() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let project = chats.fixture.channel("project", None).await;
    for channel in [Some(&project), None] {
        for mode in [
            ConversationApprovalMode::Auto,
            ConversationApprovalMode::Full,
        ] {
            let id = chats.started(APP, channel, mode).await.unwrap();
            let record = chats.record(&id).await;
            assert_eq!(record.approval_mode(), mode);
            assert_eq!(record.owner(), &caller("person", "read").owner());
            assert_eq!(record.creation().creator().as_str(), APP);
            chats
                .fixture
                .service
                .read(id, caller("person", "read"))
                .await
                .unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_fork_an_app_makes_keeps_the_sources_access_and_owner() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let source = chats.persons(ConversationApprovalMode::Full).await;
    chats.sends(&source, "say").await.unwrap();
    assert!(chats.stops(&source, "say").await);
    let fork = chats.forks(&source).await.unwrap();
    let record = chats.record(&fork).await;
    let view = chats
        .fixture
        .service
        .read(fork, caller("person", "read"))
        .await
        .unwrap();
    assert_eq!(view.handoffs[0].turns[0].plugin.as_deref(), Some("notes"));
    assert_eq!(record.approval_mode(), ConversationApprovalMode::Full);
    assert_eq!(record.owner(), &caller("person", "read").owner());
    assert_eq!(record.creation().creator().as_str(), APP);
}

#[tokio::test]
async fn spec_appchats_003_an_app_that_only_reads_others_changes_no_chat() {
    let chats = Chats::with(PluginRight::SessionsReadEverywhere);
    let project = chats.fixture.channel("project", None).await;
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    assert!(matches!(
        chats.sends(&id, "say").await,
        Err(ConversationError::NotFound)
    ));
    assert!(!chats.stops(&id, "say").await);
    assert!(chats.forks(&id).await.is_none());
    assert!(matches!(
        chats
            .started(APP, Some(&project), ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
    assert_eq!(chats.listed().await, [id.to_string()]);
}

#[tokio::test]
async fn spec_appchats_003_an_app_with_all_chats_cannot_delete_a_persons_chat() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons(ConversationApprovalMode::Ask).await;
    let service = &chats.fixture.service;
    assert!(service
        .delete(id.clone(), caller(APP, "delete"))
        .await
        .is_err());
    assert!(chats.reads(&id).await);
}

#[tokio::test]
async fn spec_appchats_004_access_ends_as_soon_as_the_credential_does() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    let started = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(chats.reads(&id).await);
    for credential in [
        Credential::Live(AppRights::new(PluginRight::SessionsRead, &[])),
        Credential::Gone,
    ] {
        chats.now(credential);
        for chat in [&id, &started] {
            assert!(!chats.reads(chat).await);
            assert!(chats.sends(chat, "say").await.is_err());
        }
        assert!(chats.listed().await.is_empty());
    }
}

#[tokio::test]
async fn spec_appchats_004_an_unreadable_credential_refuses_rather_than_admits() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    chats.now(Credential::Unreadable);
    assert!(!chats.reads(&id).await);
    assert!(chats.sends(&id, "say").await.is_err());
    assert!(chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_005_an_apps_message_is_kept_as_the_apps_and_never_the_persons() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    chats.sends(&id, "say").await.unwrap();
    let view = chats
        .fixture
        .service
        .read(id.clone(), caller("person", "read"))
        .await
        .unwrap();
    let shown: Vec<_> = view
        .messages
        .iter()
        .map(|message| (message.user_text.as_str(), message.plugin.as_deref()))
        .collect();
    assert_eq!(shown, [("hello", Some("notes"))]);
    let records = chats.fixture.origins.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].conversation_id, id);
    assert_eq!(records[0].initiator_principal_id.as_str(), APP);
    assert_eq!(
        records[0].origin,
        Some(crate::application::TurnOrigin::Plugin {
            app: "notes".into()
        })
    );
}

#[tokio::test]
async fn spec_appchats_003_chats_an_app_starts_for_its_person_count_toward_its_limit() {
    let chats = Chats::with_wiring(PluginRight::SessionsChangeEverywhere, |_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(1)));
    });
    chats.persons(ConversationApprovalMode::Auto).await;
    chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(matches!(
        chats
            .started(APP, None, ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::PrincipalLimitReached)
    ));
}

#[test]
fn spec_appchats_003_an_apps_message_never_settles_a_question_asked_of_the_person() {
    use crate::application::{service::reviewing::settle::settlement_of, TurnOrigin};
    let plugin = TurnOrigin::Plugin {
        app: "notes".into(),
    };
    for expected in [None, Some("a1")] {
        for (spoken, returns) in [(false, false), (true, false), (false, true)] {
            assert_eq!(
                settlement_of(Some(&plugin), expected, spoken, returns),
                None
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_005_a_stop_an_app_asks_for_names_the_app() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    assert!(chats.stops(&id, "mine").await);
    let service = &chats.fixture.service;
    let kept = service
        .lookup_command(
            service.commands().unwrap(),
            id.clone(),
            caller(APP, "stop"),
            crate::application::service::sending::mutation::stop_lookup_binding(
                &id,
                &caller(APP, "stop"),
                "mine",
            )
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.binding().actor().principal_id(), APP);
}

#[test]
fn spec_appchats_002_a_chat_kept_for_a_peer_is_not_there_for_an_app() {
    use crate::application::{
        AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject,
        ConversationAccessPolicyEvaluator,
    };
    let credentials = Arc::new(Credentials(Mutex::new(Credential::Live(AppRights::new(
        PluginRight::SessionsChangeEverywhere,
        &[],
    )))));
    let policy = policy(&credentials);
    let person = caller("person", "read").owner();
    let app = caller(APP, "read");
    let kept = nessa_auth_ports::domain::AppNamespace::DEFAULT;
    let signed_in = nessa_auth_ports::domain::AppNamespace::extension("notes").unwrap();
    let allowed = |namespace, action, resource| {
        matches!(
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization: &app.organization_id,
                    principal: &app.principal_id,
                    app_namespace: namespace,
                },
                action,
                resource,
                held: None,
                request: Default::default(),
                target: None,
            }),
            AccessDecision::Allow { .. }
        )
    };
    let catalogue = AccessResource::Catalogue {
        owner: &person,
        app_namespace: &kept,
    };
    let chat = AccessResource::Conversation {
        id: None,
        owner: &person,
        app_namespace: &kept,
        deleted: false,
        created_by: None,
        project_lead: None,
        asked_of: None,
        agent: None,
        made_for: None,
        full_access: false,
        decision_helper: false,
    };
    for (action, resource) in [(AccessAction::List, catalogue), (AccessAction::Read, chat)] {
        assert!(allowed(&kept, action, resource));
        assert!(!allowed(&signed_in, action, resource));
    }
}

#[tokio::test]
async fn spec_appchats_004_a_full_access_chat_is_not_driven_once_all_chats_is_off() {
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let app = PrincipalId::new(APP).unwrap();
    let project = app_project(&chats.fixture, &app).await;
    let full = chats
        .started(APP, Some(&project), ConversationApprovalMode::Full)
        .await
        .unwrap();
    let auto = chats
        .started(APP, Some(&project), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.now(Credential::Live(AppRights::new(
        PluginRight::SessionsChange,
        &[],
    )));
    assert!(matches!(
        chats.sends(&full, "say").await,
        Err(ConversationError::NotFound)
    ));
    chats.sends(&auto, "also").await.unwrap();
    for channel in [Some(&project), None] {
        assert!(chats
            .started(APP, channel, ConversationApprovalMode::Full)
            .await
            .is_err());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_question_asked_in_an_apps_turn_is_the_persons_to_answer() {
    use nessa_agent_domain::agent_execution::questions::{
        AgentQuestion, AnswerOption, AnswerShape, Question,
    };
    let chats = Chats::with(PluginRight::SessionsChangeEverywhere);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    let factory = &chats.fixture.source.factory;
    *factory.ask_questions.lock().unwrap() = vec![AgentQuestion::new(
        "Which one?",
        vec![Question::new(
            "one",
            "Which one?",
            None,
            AnswerShape::One,
            vec![AnswerOption::new("a", "A", None).unwrap()],
            None,
            false,
        )
        .unwrap()],
    )
    .unwrap()];
    let (finish, gate) = tokio::sync::oneshot::channel();
    *factory.permission_gate.lock().unwrap() = Some(gate);
    chats.sends(&id, "say").await.unwrap();
    let service = &chats.fixture.service;
    let question = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let view = service
                .read(id.clone(), caller("person", "read"))
                .await
                .unwrap();
            if let Some(entry) = view.questions.first() {
                break entry.question.clone();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the person sees the question");
    let answers = |who: &str| {
        service.answer_question(
            id.clone(),
            caller(who, "answer"),
            "say".into(),
            "question".into(),
            question.clone(),
            None,
        )
    };
    assert!(answers(APP).await.is_err());
    answers("person").await.unwrap();
    assert_eq!(factory.question_answers.lock().unwrap().len(), 1);
    finish.send(()).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_004_a_stop_ends_what_an_app_started_after_all_chats_is_off() {
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::ZERO,
        most: std::time::Duration::ZERO,
        attempts: 8,
    };
    let chats = Chats::with_wiring(
        PluginRight::SessionsChangeEverywhere,
        |_, metadata, wiring| {
            wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff,
            });
            wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
        },
    );
    let id = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.cuts_off_the_next_turn();
    chats.sends(&id, "work").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owes_a_retry(&chats, &id).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    chats.now(Credential::Live(AppRights::new(
        PluginRight::SessionsReadEverywhere,
        &[],
    )));
    let chats = chats
        .restarted_with_wiring(|_, metadata, wiring| {
            wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff,
            });
            wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
        })
        .await;
    let stopped = chats
        .fixture
        .service
        .stop_principal(&caller(APP, "stop"))
        .await;
    assert_eq!(stopped.unwrap(), 1);
    assert!(!owes_a_retry(&chats, &id).await);
}

async fn owes_a_retry(chats: &Chats, id: &ConversationId) -> bool {
    crate::application::UnfinishedTurns::marked(chats.fixture.metadata.as_ref())
        .await
        .unwrap()
        .iter()
        .any(|mark| &mark.conversation_id == id && mark.failures > 0)
}

const WAIT: std::time::Duration = std::time::Duration::from_secs(5);

async fn reached(mut done: impl FnMut() -> bool) {
    tokio::time::timeout(WAIT, async {
        while !done() {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("reached in time");
}

impl Chats {
    fn with_steering() -> Self {
        Self::with_steering_and_wiring(|_, _, _| {})
    }

    fn with_steering_and_wiring(
        configure: impl FnOnce(
            &std::path::Path,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let chats = Self::with_wiring(
            PluginRight::SessionsChangeEverywhere,
            |root, metadata, wiring| {
                wiring.agent_tool_audit = Some(Arc::new(AcceptingToolAudit));
                configure(root, metadata, wiring);
            },
        );
        let factory = &chats.fixture.source.factory;
        for on in [&factory.inject_steers, &factory.native_steering] {
            on.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        chats
    }

    fn cuts_off_the_next_turn(&self) {
        use nessa_agent_ports::agent_execution::{
            agents::AgentError,
            providers::{
                CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure,
                ObservationFailureCause, ProviderExecutionReply, ProviderSessionState,
            },
        };
        let factory = &self.fixture.source.factory;
        *factory.execution_reply.lock().unwrap() =
            Some(ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(Err(AgentError::Deadline)),
                None,
                ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                    forced: false,
                })),
            )));
        *factory.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
            AgentError::Deadline,
            ObservationFailureCause::ExecutionFailed,
        ));
    }

    fn holds_the_next_turn(&self) -> tokio::sync::oneshot::Sender<()> {
        let (finish, gate) = tokio::sync::oneshot::channel();
        *self.fixture.source.factory.execution_gate.lock().unwrap() = Some(gate);
        finish
    }

    async fn ran(&self, turns: usize) {
        let executions = &self.fixture.source.factory.executions;
        reached(|| executions.lock().unwrap().len() == turns).await;
    }

    async fn starts_a_thread(
        &self,
        id: &ConversationId,
        attempt: &str,
    ) -> Result<(), ConversationError> {
        self.uses(id, attempt, "create_thread").await
    }

    async fn uses(
        &self,
        id: &ConversationId,
        attempt: &str,
        tool: &str,
    ) -> Result<(), ConversationError> {
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        self.fixture
            .service
            .admit_agent_tool(
                id.clone(),
                attempt.into(),
                tool.into(),
                Some(new_id()),
                crate::application::AgentToolRequest {
                    logical: attempt.into(),
                    command: attempt.into(),
                },
                stopped,
            )
            .await
            .map(|_| ())
    }
}

#[tokio::test]
async fn spec_appchats_003_a_turn_an_app_steers_no_longer_acts_as_its_owner_alone() {
    let chats = Chats::with_steering();
    let finish = chats.holds_the_next_turn();
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    chats.ran(1).await;
    chats.starts_a_thread(&id, "before").await.unwrap();
    chats
        .says_as(APP, &id, "steer", SubmissionMode::Steer)
        .await
        .unwrap();
    assert!(matches!(
        chats.starts_a_thread(&id, "after").await,
        Err(ConversationError::NotFound)
    ));
    finish.send(()).unwrap();
}

#[tokio::test]
async fn spec_appchats_003_a_steer_that_never_reached_the_turn_takes_nothing_from_it() {
    let chats = Chats::with_steering();
    chats
        .fixture
        .source
        .factory
        .steers_wait_for_a_turn
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let finish = chats.holds_the_next_turn();
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    chats.ran(1).await;
    chats
        .says_as(APP, &id, "steer", SubmissionMode::Steer)
        .await
        .unwrap();
    chats.starts_a_thread(&id, "after").await.unwrap();
    finish.send(()).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_steered_turn_resumed_after_a_restart_stays_steered() {
    use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
    use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ProviderExecutionReply,
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::ZERO,
        most: std::time::Duration::ZERO,
        attempts: 8,
    };
    let chats = Chats::with_steering_and_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
    });
    let factory = &chats.fixture.source.factory;
    *factory.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)];
    *factory.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
        ExecutionReport::cancelled_locally(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    let cut_off = chats.holds_the_next_turn();
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    chats.ran(1).await;
    chats
        .says_as(APP, &id, "steer", SubmissionMode::Steer)
        .await
        .unwrap();
    let live = chats.fixture.service.live(&id).await.unwrap();
    let (chats, ()) = tokio::join!(
        chats.restarted_with_wiring(|_, metadata, wiring| {
            wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff,
            });
            wiring.agent_tool_audit = Some(Arc::new(AcceptingToolAudit));
        }),
        async {
            reached(|| live.agent.state().phase() != Phase::Ready).await;
            cut_off.send(()).unwrap();
        }
    );
    let service = &chats.fixture.service;
    let finish = chats.holds_the_next_turn();
    assert_eq!(service.resume_unfinished().await.unwrap(), 1);
    chats.ran(2).await;
    assert!(matches!(
        chats.starts_a_thread(&id, "after").await,
        Err(ConversationError::NotFound)
    ));
    finish.send(()).unwrap();
}

#[tokio::test]
async fn spec_appchats_003_a_steered_turn_continued_after_a_usage_limit_stays_steered() {
    use crate::application::{
        HistoryGeneration, ScheduleActor, ScheduleDraft, ScheduledMessageStore,
    };
    use crate::domain::ContinuationCause;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("scheduled");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("scheduled-chat-messages.sqlite3");
    let store = Arc::new(crate::infrastructure::LocalScheduledMessages::open(&path).unwrap());
    nessa_data::local::rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO preference (id, enabled, revision, settled) VALUES (1, 1, 1, 1)",
            [],
        )
        .unwrap();
    let chats = Chats::with_steering_and_wiring(|_, _, wiring| {
        wiring.scheduled_messages = Some(store.clone());
    });
    let finish = chats.holds_the_next_turn();
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    chats.ran(1).await;
    chats
        .says_as(APP, &id, "steer", SubmissionMode::Steer)
        .await
        .unwrap();
    finish.send(()).unwrap();

    store
        .accept(
            ScheduleDraft {
                conversation: id.to_string(),
                causal_execution: "mine".into(),
                execution_id: "next".into(),
                due_at_ms: 10,
                cause: ContinuationCause::ProviderLimit,
                actor: ScheduleActor::system(),
                agent: "claude".into(),
                model: "opus".into(),
                prompt: "continue".into(),
                organization_id: "org".into(),
                principal_id: "person".into(),
                surface_id: "desktop".into(),
                action_id: "action".into(),
                initiation: "owner".into(),
                grant_id: None,
                policy_revision: None,
                tools_checked: false,
                preference_revision: 1,
                history: HistoryGeneration {
                    incarnation: "history".into(),
                    position: 1,
                    generation: 0,
                },
            },
            1,
        )
        .await
        .unwrap()
        .unwrap();
    for (turn, turns, stays_steered) in [("next", 2, true), ("unrelated", 3, false)] {
        let finish = chats.holds_the_next_turn();
        chats.says("person", &id, turn).await.unwrap();
        chats.ran(turns).await;
        let started = chats.starts_a_thread(&id, turn).await;
        assert_eq!(
            matches!(started, Err(ConversationError::NotFound)),
            stays_steered,
            "{turn}"
        );
        assert_eq!(started.is_ok(), !stays_steered, "{turn}");
        finish.send(()).unwrap();
    }
}

#[test]
fn spec_appchats_002_the_decision_helpers_chat_is_not_there_for_an_app() {
    use crate::application::{
        AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject,
        ConversationAccessPolicyEvaluator,
    };
    let credentials = Arc::new(Credentials(Mutex::new(Credential::Gone)));
    let policy = policy(&credentials);
    let app = caller(APP, "ask");
    let person = caller("person", "ask").owner();
    let namespace = nessa_auth_ports::domain::AppNamespace::DEFAULT;
    let grantee = nessa_auth_ports::domain::OwnerRef::Person(PrincipalId::new("kai").unwrap());
    for (right, action) in [
        (PluginRight::SessionsChangeEverywhere, AccessAction::Locate),
        (PluginRight::SessionsChangeEverywhere, AccessAction::Act),
        (PluginRight::SessionsChangeEverywhere, AccessAction::Read),
        (
            PluginRight::SharingChangeEverywhere,
            AccessAction::ShareGrant,
        ),
        (
            PluginRight::SharingChangeEverywhere,
            AccessAction::ShareManage,
        ),
        (
            PluginRight::SharingChangeEverywhere,
            AccessAction::ShareList,
        ),
        (
            PluginRight::TerminalsChangeEverywhere,
            AccessAction::TerminalUse,
        ),
    ] {
        *credentials.0.lock().unwrap() = Credential::Live(AppRights::new(right, &[]));
        for decision_helper in [false, true] {
            let decision = policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization: &app.organization_id,
                    principal: &app.principal_id,
                    app_namespace: &namespace,
                },
                action,
                resource: AccessResource::Conversation {
                    id: None,
                    owner: &person,
                    app_namespace: &namespace,
                    deleted: false,
                    created_by: None,
                    project_lead: None,
                    asked_of: None,
                    agent: None,
                    made_for: None,
                    full_access: false,
                    decision_helper,
                },
                held: None,
                request: crate::application::RequestShape {
                    grantee: Some(&grantee),
                    ..Default::default()
                },
                target: None,
            });
            assert_eq!(
                matches!(decision, AccessDecision::Allow { .. }),
                !decision_helper,
                "{action:?}"
            );
        }
    }
}

#[tokio::test]
async fn spec_appchats_003_work_in_a_persons_own_chat_is_not_counted_as_the_apps() {
    let chats = Chats::with_wiring(PluginRight::SessionsChangeEverywhere, |_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let service = &chats.fixture.service;
    let persons = chats.persons(ConversationApprovalMode::Auto).await;
    let own = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let mut held = Vec::new();
    for (id, turn, busy) in [(&persons, "theirs", 0), (&own, "own", 1)] {
        let (finish, gate) = tokio::sync::oneshot::channel();
        *chats.fixture.source.factory.execution_gate.lock().unwrap() = Some(gate);
        held.push(finish);
        chats.sends(id, turn).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while chats
                .fixture
                .source
                .factory
                .executions
                .lock()
                .unwrap()
                .len()
                < held.len()
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the turn runs");
        let activity = service
            .principal_activity(&caller(APP, "activity"))
            .await
            .unwrap();
        assert_eq!((activity.kept, activity.busy), (1, busy));
    }
    for finish in held {
        finish.send(()).unwrap();
    }
}

#[tokio::test]
async fn spec_appchats_003_an_agent_in_an_apps_own_chat_keeps_its_tools() {
    for in_its_project in [false, true] {
        let chats = Chats::with_steering();
        chats.now(Credential::Live(AppRights::new(
            PluginRight::SessionsChange,
            &[],
        )));
        let project = chats.project_of(APP).await;
        let id = chats
            .started(
                APP,
                in_its_project.then_some(&project),
                ConversationApprovalMode::Auto,
            )
            .await
            .unwrap();
        assert_eq!(
            chats.record(&id).await.owner() == &caller("person", "read").owner(),
            in_its_project
        );
        let finish = chats.holds_the_next_turn();
        chats.sends(&id, "own").await.unwrap();
        chats.ran(1).await;
        chats.starts_a_thread(&id, "sent").await.unwrap();
        chats
            .says_as(APP, &id, "steer", SubmissionMode::Steer)
            .await
            .unwrap();
        chats.starts_a_thread(&id, "steered").await.unwrap();
        if in_its_project {
            for (left, admitted) in [
                (
                    PluginRight::SessionsChange,
                    &["create_thread", "send_message", "stop_thread", "subscribe"][..],
                ),
                (
                    PluginRight::Everything,
                    &["create_thread", "send_message", "stop_thread", "subscribe"][..],
                ),
                (PluginRight::SessionsRead, &["subscribe"][..]),
                (PluginRight::RecordsChange, &[][..]),
            ] {
                chats.now(Credential::Live(AppRights::new(left, &[])));
                for tool in ["create_thread", "send_message", "stop_thread", "subscribe"] {
                    let used = chats
                        .uses(&id, &format!("{}-{tool}", left.as_str()), tool)
                        .await;
                    let wanted = admitted.contains(&tool);
                    assert_eq!(used.is_ok(), wanted, "{left:?} {tool}: {used:?}");
                }
            }
        }
        finish.send(()).unwrap();
    }
}

const DOCUMENT_TOOLS: [&str; 3] = ["publish_file", "edit_artifact", "reply_to_artifact_comment"];

#[tokio::test]
async fn spec_appchats_006_an_apps_agent_writes_documents_only_while_the_app_may_change_them() {
    let chats = Chats::with_steering();
    let project = chats.project_of(APP).await;
    let id = chats
        .started(APP, Some(&project), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let finish = chats.holds_the_next_turn();
    chats.sends(&id, "own").await.unwrap();
    chats.ran(1).await;
    for (held, admitted) in [
        (PluginRight::ArtifactsChange, true),
        (PluginRight::ArtifactsChangeEverywhere, true),
        (PluginRight::ArtifactsRead, false),
        (PluginRight::SessionsChange, false),
    ] {
        chats.now(Credential::Live(AppRights::new(held, &[])));
        for tool in DOCUMENT_TOOLS {
            let attempt = format!("{}-{tool}", held.as_str());
            let used = chats.uses(&id, &attempt, tool).await;
            assert_eq!(used.is_ok(), admitted, "{held:?} {tool}: {used:?}");
        }
    }
    chats.now(Credential::Unreadable);
    for tool in DOCUMENT_TOOLS {
        let used = chats.uses(&id, &format!("unread-{tool}"), tool).await;
        assert!(
            matches!(used, Err(ConversationError::Unavailable)),
            "{tool}"
        );
    }
    finish.send(()).unwrap();
}

#[tokio::test]
async fn spec_appchats_006_a_persons_turn_in_an_apps_chat_writes_documents_whatever_the_app_may() {
    let chats = Chats::with_steering();
    let project = chats.project_of(APP).await;
    let id = chats
        .started(APP, Some(&project), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let finish = chats.holds_the_next_turn();
    chats
        .says_as("person", &id, "theirs", SubmissionMode::Queue)
        .await
        .unwrap();
    chats.ran(1).await;
    chats.now(Credential::Unreadable);
    for tool in DOCUMENT_TOOLS {
        chats.uses(&id, tool, tool).await.unwrap();
    }
    finish.send(()).unwrap();
}

#[derive(Default)]
struct Shares(Mutex<Vec<crate::application::ResourceShareChange>>);

impl crate::application::ResourceShares for Shares {
    fn change_share(
        &self,
        change: crate::application::ResourceShareChange,
    ) -> crate::application::ConversationFuture<'_, crate::application::ResourceShareReceipt> {
        self.0.lock().unwrap().push(change);
        Box::pin(async {
            Ok(crate::application::ResourceShareReceipt {
                applied: true,
                revision: Some(1),
            })
        })
    }

    fn replayed<'a>(
        &'a self,
        _: &'a crate::application::SharedTarget,
        _: &'a PrincipalId,
        _: &'a str,
    ) -> crate::application::ConversationFuture<'a, Option<crate::application::ResourceShareReceipt>>
    {
        Box::pin(async { Ok(None) })
    }

    fn shares_of<'a>(
        &'a self,
        _: &'a crate::application::SharedTarget,
    ) -> crate::application::ConversationFuture<'a, Vec<crate::application::ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn shared_with<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [nessa_auth_ports::domain::OwnerRef],
        _: Option<&'a crate::application::ReceivedCursor>,
        _: usize,
    ) -> crate::application::ConversationFuture<'a, Vec<crate::application::ResourceShare>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn live_org_qualified_subjects<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: u64,
    ) -> crate::application::ConversationFuture<'a, Vec<crate::application::OrgQualifiedShareSubject>>
    {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[tokio::test]
async fn spec_appright_016_an_app_shares_its_own_work_or_its_persons_as_its_right_says() {
    use crate::application::{ResourceShareTransition, ShareAsk};
    use nessa_auth_ports::{
        application::resource_shares::{ShareRole, SharedKind},
        domain::OwnerRef,
    };

    let shares = Arc::new(Shares::default());
    let chats = Chats::with_wiring(PluginRight::SessionsChange, |_, _, wiring| {
        wiring.resource_shares = Some(shares.clone());
    });
    let auto = ConversationApprovalMode::Auto;
    let service = &chats.fixture.service;
    let own = chats.project_of(APP).await;
    let other_app = chats.project_of("app:person:other").await;
    let mine = chats.fixture.channel("project", None).await;
    let in_own = chats.started("person", Some(&own), auto).await.unwrap();
    let in_mine = chats.started("person", Some(&mine), auto).await.unwrap();
    let removed = chats.persons_said(auto).await;
    let someones = chats.started("someone", None, auto).await.unwrap();
    let work = [
        (SharedKind::Channel, own.id().to_string(), 0),
        (SharedKind::Conversation, in_own.to_string(), 0),
        (SharedKind::Channel, mine.id().to_string(), 1),
        (SharedKind::Channel, other_app.id().to_string(), 1),
        (SharedKind::Conversation, in_mine.to_string(), 1),
        (SharedKind::Conversation, someones.to_string(), 2),
    ];
    let change = |kind, id: &str, who: &str, revoke| {
        let ask = ShareAsk {
            kind,
            id: id.to_owned(),
            subject: OwnerRef::Person(PrincipalId::new(who).unwrap()),
            transition: if revoke {
                ResourceShareTransition::Revoke
            } else {
                ResourceShareTransition::Grant {
                    role: ShareRole::Read,
                    ends_at_ms: None,
                }
            },
            expected_revision: None,
            enterprise_subject: false,
        };
        async move {
            service
                .share_change(&caller(APP, "share"), ask, 1, async { Ok(true) })
                .await
                .is_ok()
        }
    };
    for held in PluginRight::ALL {
        chats.now(Credential::Live(AppRights::new(held, &[])));
        let (changes, reads) = match held {
            PluginRight::SharingChangeEverywhere | PluginRight::Everything => (2, 2),
            PluginRight::SharingReadEverywhere => (0, 2),
            PluginRight::SharingChange => (1, 1),
            PluginRight::SharingRead => (0, 1),
            _ => (0, 0),
        };
        for (kind, id, distance) in &work {
            let listed = service
                .shares_on(&caller(APP, "list"), *kind, id.clone())
                .await;
            assert_eq!(listed.is_ok(), *distance < reads, "{held:?} {id}");
            for revoke in [false, true] {
                let done = change(*kind, id, "kai", revoke).await;
                assert_eq!(done, *distance < changes, "{held:?} {id} {revoke}");
            }
            assert!(!change(*kind, id, "person", false).await, "{held:?} {id}");
            let outside = nessa_auth_ports::domain::org_statement::org_qualified(
                &OrganizationId::new("elsewhere").unwrap(),
                "kai",
            )
            .unwrap();
            assert!(!change(*kind, id, &outside, false).await, "{held:?} {id}");
        }
    }
    {
        let made = shares.0.lock().unwrap();
        assert!(!made.is_empty());
        assert!(made.iter().all(|change| change.initiator.as_str() == APP));
    }

    chats.now(Credential::Live(AppRights::new(
        PluginRight::SharingChangeEverywhere,
        &[],
    )));
    service
        .delete(removed.clone(), caller("person", "delete"))
        .await
        .unwrap();
    let id = removed.to_string();
    assert!(!change(SharedKind::Conversation, &id, "kai", false).await);
    assert!(change(SharedKind::Conversation, &id, "kai", true).await);
    chats.now(Credential::Gone);
    assert!(!change(SharedKind::Channel, own.id().as_str(), "kai", true).await);
}

#[tokio::test]
async fn spec_appright_017_an_app_opens_a_terminal_only_where_its_persons_work_is() {
    use crate::application::TerminalOrigin;

    let chats = Chats::with(PluginRight::SessionsChange);
    let auto = ConversationApprovalMode::Auto;
    let service = &chats.fixture.service;
    let mine = chats.fixture.channel("project", None).await;
    let someones = service
        .create_channel(
            caller("someone", "theirs"),
            caller("someone", "theirs").owner(),
            "theirs".into(),
            request(None),
        )
        .await
        .unwrap();
    let live = chats.persons(auto).await;
    let removed = chats.persons_said(auto).await;
    let their_chat = chats.started("someone", None, auto).await.unwrap();
    service
        .delete(removed.clone(), caller("person", "delete"))
        .await
        .unwrap();
    let places = [
        (TerminalOrigin::Channel(None), true),
        (TerminalOrigin::Channel(Some(mine.id().clone())), true),
        (TerminalOrigin::Conversation(live), true),
        (TerminalOrigin::Channel(Some(someones.id().clone())), false),
        (TerminalOrigin::Conversation(removed), false),
        (TerminalOrigin::Conversation(their_chat), false),
    ];
    for held in PluginRight::ALL {
        chats.now(Credential::Live(AppRights::new(held, &[])));
        for (origin, persons) in &places {
            let placed = service.terminal_place(&caller(APP, "open"), origin).await;
            let refused = matches!(
                placed,
                Err(ConversationError::NotFound | ConversationError::ChannelNotFound)
            );
            let allowed = *persons && held.includes(PluginRight::TerminalsChangeEverywhere);
            assert_eq!(!refused, allowed, "{held:?} {origin:?} {placed:?}");
        }
    }
    chats.now(Credential::Gone);
    for (origin, _) in &places {
        assert!(service
            .terminal_place(&caller(APP, "open"), origin)
            .await
            .is_err());
    }
}

#[derive(Default)]
struct WindowChanges(Mutex<Vec<crate::application::WindowControlAuditRecord>>);

impl crate::application::WindowControlAudit for WindowChanges {
    fn record(
        &self,
        record: crate::application::WindowControlAuditRecord,
    ) -> crate::application::ConversationFuture<'_, ()> {
        self.0.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn spec_appright_014_an_app_sees_and_arranges_its_persons_window_only_with_that_right() {
    use crate::application::{WindowControlVia, WindowTarget};
    use nessa_workspace_windows::{
        PaneContent, WindowAction, WindowAnswer, WindowArrangement, WindowColumn, WindowPane,
        WindowPanel, WindowShowing, WindowSide, WorkspaceWindow,
    };

    const WINDOW: &str = "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6";
    let changes = Arc::new(WindowChanges::default());
    let chats = Chats::with_wiring(PluginRight::WindowChange, |_, _, wiring| {
        wiring.window_control_audit = Some(changes.clone());
    });
    let service = &chats.fixture.service;
    let app = caller(APP, "window");
    let person = PrincipalId::new("person").unwrap();
    let other = PrincipalId::new("other").unwrap();
    let (slot, mut commands) =
        service
            .workspace_windows()
            .open(app.organization_id.clone(), person.clone(), 1);
    let pane = WindowPane::new(100, true, PaneContent::Draft).unwrap();
    let window = WorkspaceWindow::new(
        WindowArrangement::Columns,
        true,
        true,
        WindowShowing::Panes,
        WindowPanel::new(false, vec![], None).unwrap(),
        vec![WindowColumn::new(100, vec![pane]).unwrap()],
    )
    .unwrap();
    slot.publish(WINDOW, 1, Some(window));
    let fold = |acts_for: &PrincipalId| {
        service.control_window(
            &app,
            WindowControlVia::App {
                acts_for: acts_for.clone(),
            },
            WindowTarget::Newest,
            WindowAction::Show {
                side: WindowSide::Sidebar,
                open: false,
            },
        )
    };
    let everywhere = [
        PluginRight::WindowReadEverywhere,
        PluginRight::WindowChangeEverywhere,
        PluginRight::Everything,
    ];
    for held in PluginRight::ALL {
        chats.now(Credential::Live(AppRights::new(held, &[])));
        let seen = service.open_windows(&app, &person).await;
        assert_eq!(seen.is_ok(), everywhere.contains(&held), "{held:?}");
        assert!(service.open_windows(&app, &other).await.is_err());
        if held.includes(PluginRight::WindowChangeEverywhere) {
            let (done, ()) = tokio::join!(fold(&person), async {
                let command = commands.recv().await.unwrap();
                slot.answer(WINDOW, command.id, WindowAnswer::Unchanged { revision: 1 });
            });
            assert_eq!(done.unwrap().window_id, WINDOW);
            let made = changes.0.lock().unwrap().last().unwrap().clone();
            assert_eq!(made.caller.principal_id.as_str(), APP);
            assert_eq!(
                made.via,
                WindowControlVia::App {
                    acts_for: person.clone()
                }
            );
        } else {
            assert!(fold(&person).await.is_err(), "{held:?}");
        }
        assert!(fold(&other).await.is_err(), "{held:?}");
        assert!(commands.try_recv().is_err(), "{held:?}");
    }
    chats.now(Credential::Gone);
    assert!(service.open_windows(&app, &person).await.is_err());
}

#[cfg(unix)]
#[path = "app_artifacts.rs"]
mod app_artifacts;
#[path = "app_projects.rs"]
mod app_projects;
