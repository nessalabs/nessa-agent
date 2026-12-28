use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::{
    application::ports::AccessAdmission, application::ports::AccessError,
    application::ports::AccessHold, application::ports::AccessReader, application::ports::Clock,
    application::ports::PortFuture,
};
use nessa_auth::{
    domain::CredentialId, domain::GroupId, domain::MembershipRole, domain::OrganizationId,
};
use nessa_contract_people::methods::{
    AgentProfilesAddConnector, AgentProfilesDelete, AgentProfilesList,
    AgentProfilesRemoveConnector, AgentProfilesSave, ConnectorsAuthorize, ConnectorsCreate,
    ConnectorsDelete, ConnectorsList, ConnectorsRevoke, GithubAppGet, GithubAppRegister,
};
use nessa_conversation::application::agent_profiles::{
    profile_id_from_entropy, AgentProfile, ProfileChange, ProfileName,
};
use nessa_conversation::application::{
    ConversationProfiles, ListedConnector, ListedProfile, ProfileTarget, RegistryApplied,
    RegistryCaller, TeamModel, TeamRegistryError,
};
use nessa_conversation::domain::ProfileId;
use nessa_deployment_core::Revision;
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person, SignedIn};
use nessa_gateway_frame::Handle;
use nessa_gateway_people::{ConnectorSignIns, RegisteredApp, TeamArea, TeamGithub, TeamRegistry};
use nessa_github_access::{Begun, Initiated, InstallationFailure, RegistryFailure};
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, TeamConnector,
};
use nessa_mcp_authorization::application::team_owner::{
    TeamAuthorize, TeamAuthorizeRefusal, TeamConnectorStatus, TeamRevoke,
};
use nessa_mcp_authorization::application::RecordFailure;
use nessa_mcp_authorization::domain::{ConsentAttempts, RetireTicket};
use nessa_product_values::Method;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

const NOW: u64 = 150_000;
const CHAT: &str = "00000000-0000-4000-8000-000000000001";
const PROJECT: &str = "ch_aaaaaaaaaa";
const PROFILE: &str = "pf_aaaaaaaaaa";
const CONNECTOR: &str = "cn_aaaaaaaaaa";

struct At;

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

struct Admission(Option<Arc<Steps>>);

impl AccessAdmission for Admission {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold> {
        Box::pin(async move {
            let steps = self.0.as_ref().ok_or(AccessError::CredentialRevoked)?;
            let ada = SignedIn::now("ada", "acme", MembershipRole::Admin);
            Ok(AccessHold::held(
                ada.read(credential).await?,
                steps.hold.clone(),
            ))
        })
    }
}

#[derive(Debug, PartialEq)]
enum Asked {
    Profile {
        request: String,
        expected: u64,
        change: ProfileChange,
        creates: bool,
        allowed_now: Result<(), TeamRegistryError>,
    },
    Connector {
        request: String,
        expected: u64,
        change: ConnectorChange,
    },
}

#[derive(Default)]
struct Steps {
    hold: Arc<()>,
    taken: Mutex<Vec<(&'static str, bool)>>,
}

impl Steps {
    fn take(&self, step: &'static str) {
        let held = Arc::strong_count(&self.hold) > 1;
        self.taken.lock().unwrap().push((step, held));
    }

    fn taken(&self) -> Vec<(&'static str, bool)> {
        self.taken.lock().unwrap().clone()
    }
}

struct Registry {
    fails: Option<TeamRegistryError>,
    made: Option<TeamConnector>,
    models: Mutex<Result<Option<Vec<TeamModel>>, TeamRegistryError>>,
    steps: Arc<Steps>,
    asked: Mutex<Vec<Asked>>,
}

impl Registry {
    fn told<T>(&self, who: RegistryCaller<'_>, answer: T) -> Result<T, TeamRegistryError> {
        assert_eq!(who.role, MembershipRole::Admin);
        assert_eq!(who.caller.principal_id.as_str(), "ada");
        self.steps.take("registry");
        self.fails.map_or(Ok(answer), Err)
    }
}

fn applied() -> RegistryApplied {
    RegistryApplied {
        applied: true,
        revision: Revision::new(8),
    }
}

fn offered(model: &str) -> TeamModel {
    TeamModel {
        agent: AgentId::CLAUDE,
        model: ConversationModelId::new(model).unwrap(),
        display_name: "Claude".to_owned(),
    }
}

fn kept_profile() -> ListedProfile {
    ListedProfile {
        profile: AgentProfile {
            id: ProfileId::new(PROFILE).unwrap(),
            owner: GroupId::new("team").unwrap(),
            name: ProfileName::new("Reviewer").unwrap(),
            agent: AgentId::CLAUDE,
            model: ConversationModelId::new("claude-model").unwrap(),
            approval_mode: ConversationApprovalMode::Auto,
            connectors: [ConnectorId::new(CONNECTOR).unwrap()].into(),
        },
        bound: 3,
    }
}

fn github(installation: u64) -> ConnectorKind {
    ConnectorKind::GithubApp {
        app: 7,
        installation,
        host: "github.com".to_owned(),
    }
}

fn connector(kind: ConnectorKind) -> TeamConnector {
    TeamConnector {
        id: ConnectorId::new(CONNECTOR).unwrap(),
        owner: GroupId::new("team").unwrap(),
        kind,
        name: ConnectorName::new("Slack").unwrap(),
    }
}

fn slack() -> ConnectorKind {
    ConnectorKind::remote_mcp("https://slack.example/mcp").unwrap()
}

#[async_trait]
impl TeamRegistry for Registry {
    async fn profiles(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedProfile>), TeamRegistryError> {
        assert_eq!(owner.map(GroupId::as_str), Some("team"));
        self.told(who, (Revision::new(7), vec![kept_profile()]))
    }

    async fn profiles_for(
        &self,
        who: RegistryCaller<'_>,
        target: ProfileTarget<'_>,
    ) -> Result<ConversationProfiles, TeamRegistryError> {
        let bound = match target {
            ProfileTarget::Conversation(chat) => {
                assert_eq!(chat.to_string(), CHAT);
                Some(ProfileId::new(PROFILE).unwrap())
            }
            ProfileTarget::Channel(project) => {
                assert_eq!(project.as_str(), PROJECT);
                None
            }
        };
        let answer = ConversationProfiles {
            revision: Revision::new(7),
            profiles: vec![kept_profile()],
            bound,
        };
        self.told(who, answer)
    }

    async fn models(
        &self,
        _: RegistryCaller<'_>,
        owner: &GroupId,
        _: Option<AgentId>,
    ) -> Result<Option<Vec<TeamModel>>, TeamRegistryError> {
        assert_eq!(owner.as_str(), "team");
        self.models.lock().unwrap().clone()
    }

    async fn change_profile(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ProfileChange,
        creates: bool,
        allowed_now: Result<(), TeamRegistryError>,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        self.asked.lock().unwrap().push(Asked::Profile {
            request: request.to_owned(),
            expected: expected.get(),
            change,
            creates,
            allowed_now,
        });
        self.told(who, applied())
    }

    async fn connectors(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedConnector>), TeamRegistryError> {
        assert_eq!(owner, None);
        let listed = [slack(), github(5)].map(|kind| ListedConnector {
            connector: connector(kind),
            attached_to: vec![ProfileId::new(PROFILE).unwrap()],
        });
        self.told(who, (Revision::new(7), listed.into()))
    }

    async fn change_connector(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        self.asked.lock().unwrap().push(Asked::Connector {
            request: request.to_owned(),
            expected: expected.get(),
            change,
        });
        self.told(who, applied())
    }

    async fn connector_made(
        &self,
        who: RegistryCaller<'_>,
        _: &ConnectorId,
    ) -> Result<Option<TeamConnector>, TeamRegistryError> {
        self.told(who, self.made.clone())
    }

    async fn may_connect_github(
        &self,
        who: RegistryCaller<'_>,
        _: &ConnectorId,
        owner: &GroupId,
    ) -> Result<(), TeamRegistryError> {
        assert_eq!(owner.as_str(), "team");
        self.told(who, ())
    }

    async fn connector_to_manage(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        id: &ConnectorId,
    ) -> Result<TeamConnector, TeamRegistryError> {
        assert_eq!((expected.get(), id.as_str()), (7, CONNECTOR));
        self.told(who, connector(slack()))
    }

    async fn may_manage_github_app(
        &self,
        who: RegistryCaller<'_>,
    ) -> Result<(), TeamRegistryError> {
        self.told(who, ())
    }
}

struct SignIns {
    steps: Arc<Steps>,
    authorize: Result<TeamAuthorize, TeamAuthorizeRefusal>,
    revoke: Result<TeamRevoke, RecordFailure>,
    remove_fails: AtomicU32,
    removes: AtomicU32,
    asked: Mutex<Vec<String>>,
}

impl Default for SignIns {
    fn default() -> Self {
        Self {
            steps: Arc::default(),
            authorize: Ok(TeamAuthorize::Ready { generation: 4 }),
            revoke: Ok(TeamRevoke::Removed),
            remove_fails: AtomicU32::new(0),
            removes: AtomicU32::new(0),
            asked: Mutex::default(),
        }
    }
}

#[async_trait]
impl ConnectorSignIns for SignIns {
    fn ticket(&self) -> RetireTicket {
        self.steps.take("ticket");
        ConsentAttempts::new().ticket()
    }

    async fn status(&self, _: &OrganizationId, connector: &TeamConnector) -> TeamConnectorStatus {
        match connector.kind {
            ConnectorKind::RemoteMcp { .. } => TeamConnectorStatus::Ready { generation: 4 },
            ConnectorKind::GithubApp { .. } => TeamConnectorStatus::NotRequired,
        }
    }

    async fn authorize(
        &self,
        organization: &OrganizationId,
        connector: &TeamConnector,
        request: &str,
        _: RetireTicket,
        initiator: &str,
    ) -> Result<TeamAuthorize, TeamAuthorizeRefusal> {
        self.steps.take("authorize");
        assert_eq!(organization.as_str(), "acme");
        assert_eq!(connector.id.as_str(), CONNECTOR);
        let mut asked = self.asked.lock().unwrap();
        asked.push(format!("{initiator} asks {request}"));
        self.authorize.clone()
    }

    async fn revoke_once(
        &self,
        _: &OrganizationId,
        _: &ConnectorId,
        initiator: &str,
        request: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        self.steps.take("revoke");
        let mut asked = self.asked.lock().unwrap();
        asked.push(format!("{initiator} asks {request}"));
        self.revoke
    }

    async fn remove(
        &self,
        _: &OrganizationId,
        _: &ConnectorId,
        initiator: &str,
    ) -> Result<TeamRevoke, RecordFailure> {
        self.steps.take("remove");
        assert_eq!(initiator, "principal:ada");
        let tried = self.removes.fetch_add(1, Ordering::SeqCst);
        if tried < self.remove_fails.load(Ordering::SeqCst) {
            return Err(RecordFailure::Unavailable);
        }
        Ok(TeamRevoke::Removed)
    }
}

struct Github {
    app: Result<Option<RegisteredApp>, RegistryFailure>,
    installed: Result<ConnectorKind, InstallationFailure>,
}

impl Default for Github {
    fn default() -> Self {
        Self {
            app: Ok(None),
            installed: Ok(github(5)),
        }
    }
}

#[async_trait]
impl TeamGithub for Github {
    async fn app(&self) -> Result<Option<RegisteredApp>, RegistryFailure> {
        self.app.clone()
    }

    fn register(
        &self,
        initiated: Initiated,
        github_organization: Option<String>,
        now_ms: u64,
    ) -> Option<Begun> {
        assert_eq!(initiated.organization_id, "acme");
        assert_eq!(initiated.initiator, "principal:ada");
        assert_eq!((initiated.request.as_str(), now_ms), ("r1", NOW));
        (github_organization.as_deref() != Some("-")).then(|| Begun {
            start_url: "https://nessa.example/github-app/start/x".to_owned(),
            deadline_ms: 9,
        })
    }

    async fn installed(&self, _: u64) -> Result<ConnectorKind, InstallationFailure> {
        self.installed.clone()
    }
}

struct World {
    area: TeamArea,
    registry: Arc<Registry>,
}

fn world_of(
    fails: Option<TeamRegistryError>,
    made: Option<TeamConnector>,
    mut sign_ins: SignIns,
    github: Github,
) -> World {
    let steps = Arc::new(Steps::default());
    sign_ins.steps = steps.clone();
    let registry = Arc::new(Registry {
        fails,
        models: Mutex::new(Ok(Some(vec![offered("claude-model")]))),
        made,
        steps: steps.clone(),
        asked: Mutex::default(),
    });
    let area = TeamArea {
        registry: Some(registry.clone()),
        access: Arc::new(SignedIn::now("ada", "acme", MembershipRole::Admin)),
        admission: Some(Arc::new(Admission(Some(steps)))),
        sign_ins: Some(Arc::new(sign_ins)),
        github: Some(Arc::new(github)),
        clock: Arc::new(At),
    };
    World { area, registry }
}

fn world() -> World {
    world_of(None, None, SignIns::default(), Github::default())
}

fn failing(error: TeamRegistryError) -> TeamArea {
    world_of(Some(error), None, SignIns::default(), Github::default()).area
}

fn signing_in(sign_ins: SignIns) -> TeamArea {
    world_of(None, None, sign_ins, Github::default()).area
}

fn on_github(github: Github) -> TeamArea {
    world_of(None, None, SignIns::default(), github).area
}

async fn say<M: Method>(area: &TeamArea, params: Value) -> Result<Value, Said>
where
    TeamArea: Handle<M>,
{
    ask::<M>(area, &owner(person("ada", "acme")), params).await
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn saving() -> Value {
    json!({
        "requestId": "r1", "ifRevision": 7, "ownerId": "team", "name": "Reviewer",
        "agent": "claude", "model": "claude-model",
    })
}

fn with(mut params: Value, key: &str, value: Value) -> Value {
    params[key] = value;
    params
}

fn one_profile() -> Value {
    json!({ "requestId": "r1", "ifRevision": 7, "profileId": PROFILE })
}

fn both() -> Value {
    with(one_profile(), "connectorId", json!(CONNECTOR))
}

fn one_connector() -> Value {
    json!({ "requestId": "r1", "ifRevision": 7, "connectorId": CONNECTOR })
}

fn creating(kind: &str, key: &str, value: Value) -> Value {
    let params = json!({
        "requestId": "r1", "ifRevision": 7, "ownerId": "team", "name": "Slack", "kind": kind,
    });
    with(params, key, value)
}

fn creating_slack() -> Value {
    creating("remote_mcp", "url", json!("https://slack.example/mcp"))
}

fn creating_github() -> Value {
    creating("github_app", "installationId", json!(5))
}

fn changed_profile() -> Value {
    json!({ "requestId": "r1", "applied": true, "revision": 8, "profileId": PROFILE })
}

fn changed_connector() -> Value {
    json!({ "requestId": "r1", "applied": true, "revision": 8, "connectorId": CONNECTOR })
}

#[tokio::test]
async fn profiles_are_listed_for_a_team_a_chat_or_a_project() {
    let area = world().area;
    let profile = json!({
        "profileId": PROFILE, "ownerId": "team", "name": "Reviewer", "agent": "claude",
        "model": "claude-model", "approvalMode": "auto", "connectorIds": [CONNECTOR],
        "boundSessions": 3,
    });
    let listed = json!({ "revision": 7, "items": [profile] });
    let models = json!([{ "agent": "claude", "modelId": "claude-model", "displayName": "Claude" }]);
    let of_the_team = with(listed.clone(), "models", models);
    let of_the_chat = with(listed.clone(), "sessionProfileId", json!(PROFILE));
    for (params, expected) in [
        (json!({ "ownerId": "team" }), of_the_team),
        (json!({ "sessionId": CHAT }), of_the_chat),
        (json!({ "projectId": PROJECT }), listed),
    ] {
        assert_eq!(say::<AgentProfilesList>(&area, params).await, Ok(expected));
    }
}

#[tokio::test]
async fn a_list_of_profiles_names_one_thing_at_most() {
    let area = world().area;
    for params in [
        json!({ "sessionId": CHAT, "projectId": PROJECT }),
        json!({ "sessionId": CHAT, "ownerId": "team" }),
        json!({ "projectId": PROJECT, "ownerId": "team" }),
        json!({ "sessionId": "none" }),
        json!({ "projectId": "" }),
        json!({ "ownerId": "" }),
    ] {
        assert_eq!(
            say::<AgentProfilesList>(&area, params.clone()).await,
            nothing("invalid_request"),
            "{params}"
        );
    }
}

#[tokio::test]
async fn a_new_profile_keeps_its_id_when_the_request_comes_again() {
    let World { area, registry, .. } = world();
    let first = say::<AgentProfilesSave>(&area, saving()).await.unwrap();
    let again = say::<AgentProfilesSave>(&area, saving()).await.unwrap();
    let other = with(saving(), "requestId", json!("r2"));
    let other = say::<AgentProfilesSave>(&area, other).await.unwrap();
    assert_eq!(first["profileId"], again["profileId"]);
    assert_ne!(first["profileId"], other["profileId"]);
    let asked = registry.asked.lock().unwrap();
    let Asked::Profile {
        request,
        expected,
        change: ProfileChange::Save(saved),
        creates,
        allowed_now,
    } = &asked[0]
    else {
        panic!("a profile is saved")
    };
    assert_eq!((request.as_str(), *expected, *creates), ("r1", 7, true));
    assert_eq!(*allowed_now, Ok(()));
    assert_eq!(saved.approval_mode, ConversationApprovalMode::Ask);
    assert_ne!(saved.id, profile_id_from_entropy([0; 10]));
    assert_eq!(registry.steps.taken(), [("registry", true); 3]);
}

#[tokio::test]
async fn saving_a_kept_profile_says_its_approval_mode() {
    let World { area, registry, .. } = world();
    let kept = with(saving(), "profileId", json!(PROFILE));
    assert_eq!(
        say::<AgentProfilesSave>(&area, kept.clone()).await,
        nothing("invalid_request")
    );
    let kept = with(kept, "approvalMode", json!("full"));
    assert_eq!(
        say::<AgentProfilesSave>(&area, kept).await,
        Ok(changed_profile())
    );
    let asked = registry.asked.lock().unwrap();
    assert!(matches!(
        &asked[..],
        [Asked::Profile { creates: false, change: ProfileChange::Save(saved), .. }]
            if saved.approval_mode == ConversationApprovalMode::Full
    ));
}

#[tokio::test]
async fn a_model_nobody_offers_is_left_for_the_registry_to_judge_after_a_repeat() {
    for (models, allowed_now) in [
        (
            Ok(Some(vec![offered("other")])),
            TeamRegistryError::ModelUnknown,
        ),
        (
            Err(TeamRegistryError::Unavailable),
            TeamRegistryError::Unavailable,
        ),
    ] {
        let World { area, registry } = world();
        *registry.models.lock().unwrap() = models;
        say::<AgentProfilesSave>(&area, saving()).await.unwrap();
        assert!(matches!(
            &registry.asked.lock().unwrap()[..],
            [Asked::Profile { allowed_now: Err(error), .. }] if *error == allowed_now
        ));
    }
}

#[tokio::test]
async fn a_profile_that_is_not_well_formed_is_refused_before_anything_is_asked() {
    let World { area, registry, .. } = world();
    for (key, value) in [
        ("agent", json!("No Body")),
        ("name", json!(" padded ")),
        ("ownerId", json!("")),
        ("profileId", json!("nope")),
    ] {
        assert_eq!(
            say::<AgentProfilesSave>(&area, with(saving(), key, value)).await,
            nothing("invalid_request"),
            "{key}"
        );
    }
    let opencode = with(saving(), "agent", json!("opencode"));
    assert_eq!(
        say::<AgentProfilesSave>(&area, opencode).await,
        nothing("profile_agent_unsupported")
    );
    assert!(registry.steps.taken().is_empty());
}

#[tokio::test]
async fn a_profile_goes_or_gets_and_loses_a_connector() {
    let World { area, registry, .. } = world();
    let said = [
        say::<AgentProfilesDelete>(&area, one_profile()).await,
        say::<AgentProfilesAddConnector>(&area, both()).await,
        say::<AgentProfilesRemoveConnector>(&area, both()).await,
    ];
    assert_eq!(said, [(); 3].map(|()| Ok(changed_profile())));
    let (profile, connector) = (
        ProfileId::new(PROFILE).unwrap(),
        ConnectorId::new(CONNECTOR).unwrap(),
    );
    let changes = [
        ProfileChange::Remove(profile.clone()),
        ProfileChange::Attach(profile.clone(), connector.clone()),
        ProfileChange::Detach(profile, connector),
    ];
    let expected = changes.map(|change| Asked::Profile {
        request: "r1".to_owned(),
        expected: 7,
        change,
        creates: false,
        allowed_now: Ok(()),
    });
    assert_eq!(*registry.asked.lock().unwrap(), expected);
    assert_eq!(registry.steps.taken(), [("registry", true); 3]);
}

#[tokio::test]
async fn each_refusal_of_a_profile_change_says_that_nothing_happened() {
    use TeamRegistryError as Error;
    for (error, code) in [
        (Error::Forbidden, "not_allowed"),
        (Error::OwnerNotFound, "profile_owner_not_found"),
        (Error::ProfileNotFound, "profile_not_found"),
        (Error::AgentUnsupported, "profile_agent_unsupported"),
        (Error::ModelUnknown, "profile_model_unknown"),
        (Error::ProfileCapacity, "profile_limit_reached"),
        (Error::Unavailable, "unavailable"),
        (Error::Invalid, "invalid_request"),
        (Error::Reused, "request_reused"),
    ] {
        let area = failing(error);
        assert_eq!(
            say::<AgentProfilesSave>(&area, saving()).await,
            nothing(code)
        );
    }
    let area = failing(Error::ProfileInUse);
    assert_eq!(
        say::<AgentProfilesDelete>(&area, one_profile()).await,
        nothing("profile_in_use")
    );
    for (error, code) in [
        (Error::ConnectorNotFound, "connector_not_found"),
        (Error::NotAttachable, "connector_not_attachable"),
        (Error::ProfileCapacity, "profile_limit_reached"),
    ] {
        let area = failing(error);
        assert_eq!(
            say::<AgentProfilesAddConnector>(&area, both()).await,
            nothing(code)
        );
    }
    let area = failing(Error::Forbidden);
    assert_eq!(
        say::<AgentProfilesRemoveConnector>(&area, both()).await,
        nothing("not_allowed")
    );
}

#[tokio::test]
async fn a_change_whose_save_got_no_answer_may_have_happened() {
    let area = failing(TeamRegistryError::Unsettled);
    let profile = unknown("unavailable");
    assert_eq!(say::<AgentProfilesSave>(&area, saving()).await, profile);
    assert_eq!(
        say::<AgentProfilesDelete>(&area, one_profile()).await,
        profile
    );
    assert_eq!(
        say::<AgentProfilesAddConnector>(&area, both()).await,
        profile
    );
    assert_eq!(
        say::<AgentProfilesRemoveConnector>(&area, both()).await,
        profile
    );
    let connector = unknown("unavailable");
    assert_eq!(
        say::<ConnectorsCreate>(&area, creating_slack()).await,
        connector
    );
    assert_eq!(
        say::<ConnectorsDelete>(&area, one_connector()).await,
        connector
    );
}

#[tokio::test]
async fn a_revision_that_moved_is_told() {
    let area = failing(TeamRegistryError::Stale(Revision::new(9)));
    let moved = Err((
        Happened::Nothing,
        "revision_moved",
        Some(json!({ "revision": 9 })),
    ));
    assert_eq!(say::<AgentProfilesSave>(&area, saving()).await, moved);
    assert_eq!(
        say::<ConnectorsCreate>(&area, creating_slack()).await,
        moved
    );
    assert_eq!(
        say::<ConnectorsAuthorize>(&area, one_connector()).await,
        moved
    );
    assert_eq!(say::<ConnectorsRevoke>(&area, one_connector()).await, moved);
}

#[tokio::test]
async fn connectors_are_listed_with_their_sign_in() {
    let World { mut area, .. } = world();
    let connectors = |statuses: [&str; 2], generation: Option<u64>| {
        let mut slack = json!({
            "connectorId": CONNECTOR, "ownerId": "team", "kind": "remote_mcp", "name": "Slack",
            "url": "https://slack.example/mcp", "status": statuses[0], "attachedTo": [PROFILE],
        });
        if let Some(generation) = generation {
            slack["generation"] = json!(generation);
        }
        let github = json!({
            "connectorId": CONNECTOR, "ownerId": "team", "kind": "github_app", "name": "Slack",
            "installationId": 5, "status": statuses[1], "attachedTo": [PROFILE],
        });
        Ok(json!({ "revision": 7, "items": [slack, github] }))
    };
    assert_eq!(
        say::<ConnectorsList>(&area, json!({})).await,
        connectors(["ready", "not_required"], Some(4))
    );
    area.sign_ins = None;
    assert_eq!(
        say::<ConnectorsList>(&area, json!({})).await,
        connectors(["unavailable", "not_required"], None)
    );
}

#[tokio::test]
async fn a_connector_is_made_for_a_service_or_an_installation_github_knows() {
    for (params, kind) in [(creating_slack(), slack()), (creating_github(), github(5))] {
        let World { area, registry, .. } = world();
        let made = say::<ConnectorsCreate>(&area, params).await.unwrap();
        let asked = registry.asked.lock().unwrap();
        let [Asked::Connector {
            change: ConnectorChange::Create(connector),
            expected: 7,
            ..
        }] = &asked[..]
        else {
            panic!("one connector is made")
        };
        assert_eq!(made["connectorId"], connector.id.as_str());
        assert_eq!(connector.kind, kind);
        assert_eq!(registry.steps.taken().last(), Some(&("registry", true)));
    }
}

#[tokio::test]
async fn github_is_not_asked_again_for_a_connector_that_is_made() {
    let lost = || Github {
        installed: Err(InstallationFailure::Unavailable),
        ..Github::default()
    };
    let made = Some(connector(github(5)));
    let same = world_of(None, made, SignIns::default(), lost()).area;
    assert!(say::<ConnectorsCreate>(&same, creating_github())
        .await
        .is_ok());
    let made = Some(connector(github(6)));
    let other = world_of(None, made, SignIns::default(), lost()).area;
    assert_eq!(
        say::<ConnectorsCreate>(&other, creating_github()).await,
        nothing("request_reused")
    );
}

#[tokio::test]
async fn github_says_why_an_installation_cannot_be_used() {
    for (failure, code) in [
        (
            InstallationFailure::NotRegistered,
            "github_app_not_registered",
        ),
        (
            InstallationFailure::UnknownInstallation,
            "github_installation_unknown",
        ),
        (InstallationFailure::Unavailable, "github_app_unavailable"),
    ] {
        let area = on_github(Github {
            installed: Err(failure),
            ..Github::default()
        });
        assert_eq!(
            say::<ConnectorsCreate>(&area, creating_github()).await,
            nothing(code)
        );
    }
}

#[tokio::test]
async fn a_connector_names_what_its_kind_needs_and_nothing_else() {
    let World { area, registry, .. } = world();
    for params in [
        creating("remote_mcp", "installationId", json!(5)),
        creating("github_app", "url", json!("https://slack.example/mcp")),
        with(creating_slack(), "installationId", json!(5)),
        with(creating_slack(), "name", json!(" ")),
        with(creating_github(), "ownerId", json!("")),
    ] {
        assert_eq!(
            say::<ConnectorsCreate>(&area, params.clone()).await,
            nothing("invalid_request"),
            "{params}"
        );
    }
    let nowhere = creating("remote_mcp", "url", json!("ftp://slack.example"));
    assert_eq!(
        say::<ConnectorsCreate>(&area, nowhere).await,
        nothing("connector_url_invalid")
    );
    assert!(registry.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn each_refusal_of_a_connector_change_says_that_nothing_happened() {
    use TeamRegistryError as Error;
    for (error, code) in [
        (Error::Forbidden, "not_allowed"),
        (Error::OwnerNotFound, "connector_owner_not_found"),
        (Error::ConnectorNotFound, "connector_not_found"),
        (Error::ConnectorCapacity, "connector_limit_reached"),
        (Error::Unavailable, "unavailable"),
        (Error::Reused, "request_reused"),
    ] {
        let area = failing(error);
        assert_eq!(
            say::<ConnectorsCreate>(&area, creating_slack()).await,
            nothing(code)
        );
        assert_eq!(
            say::<ConnectorsCreate>(&area, creating_github()).await,
            nothing(code)
        );
    }
    for (error, code) in [
        (Error::Forbidden, "not_allowed"),
        (Error::ConnectorNotFound, "connector_not_found"),
    ] {
        let area = failing(error);
        for said in [
            say::<ConnectorsDelete>(&area, one_connector()).await,
            say::<ConnectorsAuthorize>(&area, one_connector()).await,
            say::<ConnectorsRevoke>(&area, one_connector()).await,
        ] {
            assert_eq!(said, nothing(code));
        }
    }
    let area = failing(Error::ConnectorInUse);
    assert_eq!(
        say::<ConnectorsDelete>(&area, one_connector()).await,
        nothing("connector_in_use")
    );
}

#[tokio::test(start_paused = true)]
async fn a_removed_connector_loses_its_sign_in_and_the_answer_does_not_depend_on_it() {
    for (fails, tries) in [(0, 1), (2, 3), (9, 4)] {
        let sign_ins = Arc::new(SignIns {
            remove_fails: AtomicU32::new(fails),
            ..SignIns::default()
        });
        let World { mut area, .. } = world();
        area.sign_ins = Some(sign_ins.clone());
        assert_eq!(
            say::<ConnectorsDelete>(&area, one_connector()).await,
            Ok(changed_connector())
        );
        assert_eq!(sign_ins.removes.load(Ordering::SeqCst), tries);
    }
}

#[tokio::test]
async fn a_refused_removal_leaves_the_sign_in() {
    let sign_ins = Arc::new(SignIns::default());
    let mut area = failing(TeamRegistryError::ConnectorInUse);
    area.sign_ins = Some(sign_ins.clone());
    say::<ConnectorsDelete>(&area, one_connector())
        .await
        .unwrap_err();
    assert_eq!(sign_ins.removes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn signing_a_connector_in_says_what_is_left_to_do() {
    for (answer, expected) in [
        (
            TeamAuthorize::Ready { generation: 4 },
            json!({ "status": "ready", "generation": 4 }),
        ),
        (
            TeamAuthorize::NotRequired,
            json!({ "status": "not_required" }),
        ),
        (
            TeamAuthorize::PendingConsent {
                attempt_id: "a1".to_owned(),
                start_url: "https://nessa.example/oauth/start/x".to_owned(),
                deadline_ms: 9,
            },
            json!({
                "status": "pending_consent", "attemptId": "a1", "deadlineMs": 9,
                "consentUrl": "https://nessa.example/oauth/start/x",
            }),
        ),
    ] {
        let sign_ins = Arc::new(SignIns {
            authorize: Ok(answer),
            ..SignIns::default()
        });
        let World { mut area, registry } = world();
        area.sign_ins = Some(sign_ins.clone());
        assert_eq!(
            say::<ConnectorsAuthorize>(&area, one_connector()).await,
            Ok(expected)
        );
        assert_eq!(
            *sign_ins.asked.lock().unwrap(),
            ["principal:ada asks principal:ada\u{1f}r1"]
        );
        assert_eq!(registry.steps.taken(), [("registry", true)]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_membership_is_held_through_a_save_and_a_revoke_but_not_a_sign_in_or_a_clean_up() {
    let World { area, registry } = world();
    say::<ConnectorsAuthorize>(&area, one_connector())
        .await
        .unwrap();
    say::<ConnectorsRevoke>(&area, one_connector())
        .await
        .unwrap();
    say::<ConnectorsDelete>(&area, one_connector())
        .await
        .unwrap();
    assert_eq!(
        registry.steps.taken(),
        [
            ("ticket", false),
            ("registry", true),
            ("authorize", false),
            ("registry", true),
            ("revoke", true),
            ("registry", true),
            ("remove", false),
        ]
    );
}

#[tokio::test]
async fn a_sign_in_that_broke_off_may_have_reached_the_service() {
    use TeamAuthorizeRefusal as Refusal;
    for (refusal, said) in [
        (
            Refusal::DiscoveryFailed,
            unknown("connector_discovery_failed"),
        ),
        (
            Refusal::RegistrationUnsupported,
            unknown("connector_registration_unsupported"),
        ),
        (Refusal::Capacity, unknown("connector_limit_reached")),
        (Refusal::Removed, unknown("connector_not_found")),
        (Refusal::StoreUnavailable, unknown("unavailable")),
    ] {
        let area = signing_in(SignIns {
            authorize: Err(refusal),
            ..SignIns::default()
        });
        assert_eq!(
            say::<ConnectorsAuthorize>(&area, one_connector()).await,
            said
        );
    }
}

#[tokio::test]
async fn a_revoked_sign_in_is_gone_was_gone_or_is_in_doubt() {
    let answer = |applied: bool| {
        Ok(json!({
            "requestId": "r1", "applied": applied, "revision": 7, "connectorId": CONNECTOR,
        }))
    };
    for (revoke, said) in [
        (Ok(TeamRevoke::Removed), answer(true)),
        (Ok(TeamRevoke::Absent), answer(false)),
        (Err(RecordFailure::Unavailable), unknown("unavailable")),
    ] {
        let area = signing_in(SignIns {
            revoke,
            ..SignIns::default()
        });
        assert_eq!(say::<ConnectorsRevoke>(&area, one_connector()).await, said);
    }
}

#[tokio::test]
async fn the_github_app_is_read_and_registered_once() {
    let app = RegisteredApp {
        app_id: 7,
        slug: "acme".to_owned(),
        owner: "acme-org".to_owned(),
        install_url: "https://github.com/apps/acme/installations/new".to_owned(),
    };
    let register = json!({ "requestId": "r1" });
    let none = world().area;
    assert_eq!(
        say::<GithubAppGet>(&none, json!({})).await,
        Ok(json!({ "registered": false }))
    );
    assert_eq!(
        say::<GithubAppRegister>(&none, register.clone()).await,
        Ok(json!({
            "status": "pending", "deadlineMs": 9,
            "startUrl": "https://nessa.example/github-app/start/x",
        }))
    );
    let ill_formed = with(register.clone(), "githubOrganization", json!("-"));
    assert_eq!(
        say::<GithubAppRegister>(&none, ill_formed).await,
        nothing("invalid_request")
    );
    let registered = on_github(Github {
        app: Ok(Some(app)),
        ..Github::default()
    });
    assert_eq!(
        say::<GithubAppGet>(&registered, json!({})).await,
        Ok(json!({
            "registered": true, "githubAppId": 7, "slug": "acme", "owner": "acme-org",
            "installUrl": "https://github.com/apps/acme/installations/new",
        }))
    );
    assert_eq!(
        say::<GithubAppRegister>(&registered, register.clone()).await,
        Ok(json!({ "status": "registered" }))
    );
    let unread = on_github(Github {
        app: Err(RegistryFailure::Unavailable),
        ..Github::default()
    });
    let unavailable = nothing("github_app_unavailable");
    assert_eq!(say::<GithubAppGet>(&unread, json!({})).await, unavailable);
    assert_eq!(
        say::<GithubAppRegister>(&unread, register.clone()).await,
        unavailable
    );
    let forbidden = failing(TeamRegistryError::Forbidden);
    let refused = nothing("not_allowed");
    assert_eq!(say::<GithubAppGet>(&forbidden, json!({})).await, refused);
    assert_eq!(
        say::<GithubAppRegister>(&forbidden, register).await,
        refused
    );
}

#[tokio::test]
async fn a_gateway_that_lacks_a_part_answers_unavailable() {
    let profile = nothing("unavailable");
    let connector = nothing("unavailable");
    let mut bare = world().area;
    bare.registry = None;
    assert_eq!(
        say::<AgentProfilesList>(&bare, json!({ "ownerId": "team" })).await,
        profile
    );
    assert_eq!(say::<ConnectorsList>(&bare, json!({})).await, connector);
    for gone in [
        None,
        Some(Arc::new(Admission(None)) as Arc<dyn AccessAdmission>),
    ] {
        let World { mut area, registry } = world();
        area.admission = gone;
        assert_eq!(say::<AgentProfilesSave>(&area, saving()).await, profile);
        assert_eq!(
            say::<ConnectorsDelete>(&area, one_connector()).await,
            connector
        );
        assert!(registry.steps.taken().is_empty());
    }
    let mut area = world().area;
    area.access = Arc::new(SignedIn::now("grace", "acme", MembershipRole::Admin));
    assert_eq!(
        say::<AgentProfilesList>(&area, json!({ "ownerId": "team" })).await,
        profile
    );
    let mut area = world().area;
    (area.sign_ins, area.github) = (None, None);
    assert_eq!(
        say::<ConnectorsAuthorize>(&area, one_connector()).await,
        connector
    );
    assert_eq!(
        say::<ConnectorsCreate>(&area, creating_github()).await,
        nothing("github_app_unavailable")
    );
}
