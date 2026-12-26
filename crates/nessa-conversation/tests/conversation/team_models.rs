use super::*;
use crate::application::background_tasks::{
    BackgroundCallMatcher, BackgroundRecord, BackgroundRun, BackgroundRunner, BackgroundSource,
    BackgroundStore, BackgroundTarget, BackgroundTaskError,
};
use crate::application::{
    ChannelError, ChannelFolders, FolderRefusal, RequestedConversation, StartableAgents,
};
use crate::domain::{
    BackgroundCommand, BackgroundTaskId, Channel, ChannelDefaults, ChannelId, ChannelName,
    ChannelNotes, ChannelPath, ChannelRequest, ChannelResources, StartableAgent, StartableModel,
    TaskDelivery, TaskLifecycle, TaskOutcome, TaskStop,
};
use crate::infrastructure::{LocalBackgroundTasks, LocalChannelStore};
use nessa_agent_domain::agent_execution::executions::SharedInitiator;
use nessa_auth::domain::{Owner, OwnerRef};
use nessa_timer::{Moment, Sleep, Timer, TokioTimer};
use tokio::sync::watch;

struct NothingRuns;

impl BackgroundRunner for NothingRuns {
    fn run(
        &self,
        _: BackgroundCommand,
        _: BackgroundTarget,
        _: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome> {
        Box::pin(async { TaskOutcome::interrupted() })
    }
    fn shutdown(&self) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        Box::pin(async { Ok(()) })
    }
}

impl BackgroundCallMatcher for NothingRuns {
    fn matches(&self, _: &str, _: &BackgroundTaskId, _: &BackgroundCommand) -> bool {
        false
    }
}

struct Hurried(TokioTimer);

impl Timer for Hurried {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn sleep_until(&self, _: Moment) -> Sleep {
        self.0.sleep_until(self.0.now())
    }
}

struct Made(std::path::PathBuf);

impl ChannelFolders for Made {
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(chosen.clone())
    }
    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(path.clone())
    }
    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        ChannelPath::new(self.0.join(id.as_str())).map_err(|_| FolderRefusal::Refused)
    }
    fn let_go(&self, _: &ChannelId) -> Result<(), FolderRefusal> {
        Ok(())
    }
}

struct OneStarts;

impl StartableAgents for OneStarts {
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>> {
        Box::pin(async { Ok(self.known()) })
    }

    fn known(&self) -> Option<Vec<StartableAgent>> {
        let model = ConversationModelId::new("test").unwrap();
        Some(vec![StartableAgent {
            agent: AgentId::CLAUDE,
            default_model: model.clone(),
            models: vec![StartableModel {
                model,
                name: "Test".into(),
                modes: vec![ConversationApprovalMode::Ask],
                efforts: vec![],
            }],
        }])
    }
}

impl OnTheKey {
    fn lacks(&self, model: &str) {
        self.offered.missing.lock().unwrap().push(model.to_owned());
    }

    fn refused(&self) -> Vec<String> {
        self.offered.refused.lock().unwrap().clone()
    }

    async fn command(
        &self,
        receipts: &Arc<RecordStorage>,
        request: &str,
        initiation: Initiation,
    ) -> Result<(), MutationFailure<ConversationError>> {
        self.team
            .stored
            .service
            .submit_command(
                receipts.clone(),
                self.chat.clone(),
                Self::acting(request),
                initiation,
                false,
                request.into(),
                SubmittedMessage {
                    text: request.into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .map(|_| ())
    }

    async fn team_project(&self, home: &std::path::Path) -> Channel {
        let service = &self.team.stored.service;
        let root = home.join("projects");
        nessa_local_storage::create_directory(&root).unwrap();
        let channels = Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
        service.bind_step_agents(channels.clone());
        service.bind_startable_agents(Arc::new(OneStarts));
        service.bind_channels(channels, Arc::new(Made(root)));
        service.bind_settings_audit(Arc::new(
            crate::conversation_test_support::RecordingSettingsAudit::default(),
        ));
        let team = OwnerRef::Group(GroupId::new("team").unwrap());
        self.project("project", Owner::new(owner().organization_id, team))
            .await
    }

    async fn project(&self, request: &str, owned_by: Owner) -> Channel {
        self.team
            .stored
            .service
            .create_channel(
                Self::acting(request),
                owned_by,
                request.into(),
                ChannelRequest {
                    name: ChannelName::new("site").unwrap(),
                    folder: None,
                    defaults: ChannelDefaults {
                        agent: AgentId::CLAUDE,
                        model: self.kept.model.clone(),
                        mode: ConversationApprovalMode::Ask,
                    },
                    notes: ChannelNotes::new("").unwrap(),
                    resources: ChannelResources::new(vec![]).unwrap(),
                    coordinator_on: false,
                    twin_of: None,
                    made_for: None,
                },
            )
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn spec_macc_009_a_send_that_names_no_model_is_refused_with_who_asked_every_time() {
    let on = OnTheKey::new().await;
    let commands = tempfile::tempdir().unwrap();
    let receipts = Arc::new(RecordStorage::new(commands.path().join("receipts")).unwrap());
    on.team.stored.service.bind_commands(receipts.clone());
    on.bind("bind", &on.missing).await;
    on.lacks("second-model");
    let shared = Initiation::shared(SharedInitiator::new("kai").unwrap());
    for (initiation, who) in [
        (
            Initiation::owner(),
            owner().principal_id.as_str().to_owned(),
        ),
        (shared, "kai".to_owned()),
    ] {
        let request = format!("by-{who}");
        for _ in 0..2 {
            on.offered.refused.lock().unwrap().clear();
            let sent = on.command(&receipts, &request, initiation.clone()).await;
            assert!(matches!(
                sent.unwrap_err(),
                MutationFailure::Target(ConversationError::ModelNotOfferedByProvider)
            ));
            assert_eq!(on.refused(), [format!("second-model {} {who}", on.chat)]);
        }
    }
    on.nothing_sent().await;
    on.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_009_a_retry_of_a_saved_message_is_answered_after_its_model_left_the_key() {
    let on = OnTheKey::new().await;
    on.bind("bind", &on.kept).await;
    on.send("saved").await.unwrap();
    on.lacks("test");
    on.send("saved").await.unwrap();
    assert!(on.refused().is_empty());
    assert!(on.send("new").await.is_err());
    assert_eq!(on.refused(), [on.refusal("test")]);
    on.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_009_a_finished_commands_refused_turn_waits_for_the_next_start() {
    let on = OnTheKey::new().await;
    on.bind("bind", &on.missing).await;
    on.lacks("second-model");
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("tasks");
    nessa_local_storage::create_directory(&root).unwrap();
    let tasks = Arc::new(LocalBackgroundTasks::open(&root.join("tasks.sqlite3")).unwrap());
    let task = BackgroundTaskId::new("build").unwrap();
    let record = BackgroundRecord {
        id: task.clone(),
        command: BackgroundCommand::new("make", 120).unwrap(),
        source: BackgroundSource {
            conversation: on.chat.clone(),
            execution: "turn".into(),
            tool_call: "call".into(),
            caller: OnTheKey::acting("build"),
            workspace: root.to_str().unwrap().into(),
        },
        lifecycle: TaskLifecycle::admitted(0),
    };
    tasks.save(record, None).await.unwrap();
    let service = &on.team.stored.service;
    service.bind_background_tasks(
        tasks.clone(),
        Arc::new(NothingRuns),
        Arc::new(NothingRuns),
        Arc::new(Hurried(TokioTimer::new())),
    );
    assert_eq!(service.resume_background_tasks().await.unwrap(), 1);
    let refused = async {
        while on.refused().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), refused)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(on.refused(), [on.refusal("second-model")]);
    let kept = tasks.read(&on.chat, &task).await.unwrap().unwrap();
    assert_eq!(kept.lifecycle.delivery(), TaskDelivery::Waiting);
    on.nothing_sent().await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_008_a_team_projects_model_is_one_its_key_has() {
    let on = OnTheKey::new().await;
    let home = tempfile::tempdir().unwrap();
    let project = on.team_project(home.path()).await;
    let set = async |model: &AgentProfile| {
        let service = &on.team.stored.service;
        let caller = OnTheKey::acting("defaults");
        let model = model.model.clone();
        let changed = service.set_channel_defaults(&caller, project.id(), AgentId::CLAUDE, model);
        changed
            .await
            .map(|changed| changed.defaults().model.clone())
    };
    assert_eq!(set(&on.missing).await.unwrap(), on.missing.model);
    assert_eq!(set(&on.kept).await.unwrap(), on.kept.model);
    on.lacks("second-model");
    assert!(matches!(
        set(&on.missing).await,
        Err(ChannelError::InvalidInput)
    ));
    on.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_009_a_team_chats_agent_never_asks_the_persons_own_account() {
    let on = OnTheKey::new().await;
    let home = tempfile::tempdir().unwrap();
    let project = on.team_project(home.path()).await;
    let briefs = || std::mem::take(&mut *on.team.stored.provider.team_briefs.lock().unwrap());
    let of_a_team = |briefs: Vec<bool>| !briefs.is_empty() && briefs.iter().all(|team| *team);
    let service = &on.team.stored.service;
    briefs();

    let made = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let in_project = RequestedConversation {
        channel: Some(project.id().clone()),
        model: Some("test".into()),
        ..RequestedConversation::default()
    };
    service
        .create(made, OnTheKey::acting("create"), in_project)
        .await
        .unwrap();
    assert!(of_a_team(briefs()), "creating");

    on.bind("bind", &on.kept).await;
    on.send("first").await.unwrap();
    assert!(of_a_team(briefs()), "sending");

    on.bind("again", &on.missing).await;
    on.send("second").await.unwrap();
    assert!(of_a_team(briefs()), "moving to another model");

    let caller = OnTheKey::acting("defaults");
    let model = on.missing.model.clone();
    let changed = service.set_channel_defaults(&caller, project.id(), AgentId::CLAUDE, model);
    changed.await.unwrap();
    assert!(of_a_team(briefs()), "a project's model");
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_whodoes_005_a_team_projects_main_agent_is_not_told() {
    let on = OnTheKey::new().await;
    let home = tempfile::tempdir().unwrap();
    let teams = on.team_project(home.path()).await;
    let own = on.project("own", owner().owner()).await;
    let service = &on.team.stored.service;
    assert!(service.told_steps(&own).await.is_some());
    assert_eq!(service.told_steps(&teams).await, None);
    service.shutdown().await.unwrap();
}
