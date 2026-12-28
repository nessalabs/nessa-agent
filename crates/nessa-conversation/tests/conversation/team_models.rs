use super::*;
use crate::application::background_tasks::{
    BackgroundCallMatcher, BackgroundRecord, BackgroundRun, BackgroundRunner, BackgroundSource,
    BackgroundStore, BackgroundTarget, BackgroundTaskError,
};
use crate::application::{
    ChannelError, ChannelFolders, ChannelStore, FolderRefusal, OwnerTransfer, PlaceWrite,
    RequestedConversation, SettingsAudit, SettingsAuditRecord, StartableAgents, StepAgentStore,
};
use crate::domain::{
    BackgroundCommand, BackgroundTaskId, Channel, ChannelDefaults, ChannelId, ChannelName,
    ChannelNotes, ChannelParts, ChannelPath, ChannelPlace, ChannelRequest, ChannelResources,
    ChannelTwin, PlaceBox, StartableAgent, StartableModel, StepPick, StepPicks, TaskDelivery,
    TaskInitiator, TaskLifecycle, TaskOutcome, TaskStop,
};
use nessa_agent_domain::agent_execution::executions::SharedInitiator;
use nessa_auth_ports::{
    application::owner_moves::OwnerMoving,
    domain::{Owner, OwnerRef},
};
use nessa_conversation_core::step_agents::Step;
use nessa_timer::{Moment, Sleep, Timer, TokioTimer};
use std::{collections::HashMap, sync::Mutex};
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

struct Recorded;

impl SettingsAudit for Recorded {
    fn record(&self, _: SettingsAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn with_defaults(project: &Channel, defaults: ChannelDefaults) -> Channel {
    let parts = ChannelParts {
        name: project.name().clone(),
        folder: project.folder().clone(),
        defaults,
        notes: project.notes().clone(),
        resources: project.resources().clone(),
    };
    let id = project.id().clone();
    let request = project.request_id().to_owned();
    Channel::new(
        id,
        project.owner().clone(),
        parts,
        request,
        project.created_at_ms(),
    )
    .unwrap()
    .with_coordinator_on(project.coordinator_on())
}

#[derive(Default)]
struct ProjectsInMemory {
    projects: Mutex<Vec<Channel>>,
    chats: Mutex<HashMap<ConversationId, ChannelId>>,
}

impl ProjectsInMemory {
    fn find(&self, wanted: impl Fn(&Channel) -> bool) -> Option<Channel> {
        let projects = self.projects.lock().unwrap();
        projects.iter().find(|each| wanted(each)).cloned()
    }
}

impl ChannelStore for ProjectsInMemory {
    fn create(&self, channel: Channel) -> ConversationFuture<'_, Channel> {
        self.projects.lock().unwrap().push(channel.clone());
        Box::pin(async { Ok(channel) })
    }
    fn by_request(&self, by: &Owner, request: &str) -> ConversationFuture<'_, Option<Channel>> {
        let found = self.find(|each| each.owner() == by && each.request_id() == request);
        Box::pin(async { Ok(found) })
    }
    fn list(&self, by: &Owner) -> ConversationFuture<'_, Vec<Channel>> {
        let mut projects = self.projects.lock().unwrap().clone();
        projects.retain(|each| each.owner() == by);
        Box::pin(async { Ok(projects) })
    }
    fn get(&self, id: &ChannelId) -> ConversationFuture<'_, Option<Channel>> {
        let found = self.find(|each| each.id() == id);
        Box::pin(async { Ok(found) })
    }
    fn place(&self, chat: &ConversationId, id: &ChannelId) -> ConversationFuture<'_, ()> {
        let mut chats = self.chats.lock().unwrap();
        chats.insert(chat.clone(), id.clone());
        Box::pin(async { Ok(()) })
    }
    fn channel_of(&self, chat: &ConversationId) -> ConversationFuture<'_, Option<ChannelId>> {
        let found = self.chats.lock().unwrap().get(chat).cloned();
        Box::pin(async { Ok(found) })
    }
    fn channels_of(
        &self,
        chats: Vec<ConversationId>,
    ) -> ConversationFuture<'_, HashMap<ConversationId, ChannelId>> {
        let mut found = self.chats.lock().unwrap().clone();
        found.retain(|chat, _| chats.contains(chat));
        Box::pin(async { Ok(found) })
    }
    fn conversations_in(&self, id: &ChannelId) -> ConversationFuture<'_, Vec<ConversationId>> {
        let chats = self.chats.lock().unwrap();
        let found = chats.iter().filter(|(_, project)| *project == id);
        let found = found.map(|(chat, _)| chat.clone()).collect();
        Box::pin(async { Ok(found) })
    }
    fn set_defaults(
        &self,
        id: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> ConversationFuture<'_, Option<Channel>> {
        let mut projects = self.projects.lock().unwrap();
        let changed = projects
            .iter_mut()
            .find(|each| each.id() == id)
            .map(|each| {
                let mode = each.defaults().mode;
                *each = with_defaults(each, ChannelDefaults { agent, model, mode });
                each.clone()
            });
        Box::pin(async { Ok(changed) })
    }
    fn channel_place(&self, _: &Owner, _: &ChannelId) -> ConversationFuture<'_, ChannelPlace> {
        Box::pin(async { Ok(ChannelPlace::here()) })
    }
    fn channel_places(
        &self,
        _: &Owner,
    ) -> ConversationFuture<'_, HashMap<ChannelId, ChannelPlace>> {
        Box::pin(async { Ok(HashMap::new()) })
    }
    fn is_home_box(&self, _: &PlaceBox) -> ConversationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn forget(&self, _: &ConversationId) -> ConversationFuture<'_, ()> {
        unreachable!("no chat is deleted here")
    }
    fn remove(&self, _: &ChannelId) -> ConversationFuture<'_, bool> {
        unreachable!("no project is deleted here")
    }
    fn set_coordinator_on(
        &self,
        _: &ChannelId,
        _: bool,
    ) -> ConversationFuture<'_, Option<Channel>> {
        unreachable!("no main agent is turned on or off here")
    }
    fn set_channel_place(
        &self,
        _: &Owner,
        _: &ChannelId,
        _: u64,
        _: Option<ChannelTwin>,
    ) -> ConversationFuture<'_, PlaceWrite> {
        unreachable!("no project moves here")
    }
    fn transfer(
        &self,
        _: &ChannelId,
        _: &OwnerTransfer,
        _: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        unreachable!("no project changes owner here")
    }
}

impl StepAgentStore for ProjectsInMemory {
    fn picks(&self, _: &ChannelId) -> ConversationFuture<'_, StepPicks> {
        Box::pin(async { Ok(StepPicks::default()) })
    }
    fn set_picks(
        &self,
        _: &ChannelId,
        _: &[Step],
        _: Option<&StepPick>,
    ) -> ConversationFuture<'_, ()> {
        unreachable!("no step is given to an agent here")
    }
}

#[derive(Default)]
struct OneTask(Mutex<Option<BackgroundRecord>>);

impl BackgroundStore for OneTask {
    fn read(
        &self,
        _: &ConversationId,
        task: &BackgroundTaskId,
    ) -> BackgroundRun<'_, Result<Option<BackgroundRecord>, BackgroundTaskError>> {
        let kept = self.0.lock().unwrap().clone();
        let kept = kept.filter(|record| record.id == *task);
        Box::pin(async { Ok(kept) })
    }
    fn save(
        &self,
        record: BackgroundRecord,
        previous: Option<u64>,
    ) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        let mut kept = self.0.lock().unwrap();
        let saved = if kept.as_ref().map(|old| old.lifecycle.revision()) == previous {
            *kept = Some(record);
            Ok(())
        } else {
            Err(BackgroundTaskError::Conflict)
        };
        Box::pin(async { saved })
    }
    fn forget_conversation(
        &self,
        _: &ConversationId,
        _: TaskInitiator,
    ) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        unreachable!("no chat is deleted here")
    }
    fn pending(&self) -> BackgroundRun<'_, Result<Vec<BackgroundRecord>, BackgroundTaskError>> {
        let kept = self.0.lock().unwrap().clone();
        let kept = kept.filter(|record| record.lifecycle.retains_capacity());
        Box::pin(async { Ok(kept.into_iter().collect()) })
    }
    fn for_calls(
        &self,
        _: &ConversationId,
        _: Vec<(String, String)>,
    ) -> BackgroundRun<'_, Result<Vec<BackgroundRecord>, BackgroundTaskError>> {
        Box::pin(async { Ok(vec![]) })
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
                listed: true,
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

    async fn with_projects(home: &std::path::Path) -> Self {
        let root = home.join("projects");
        nessa_local_storage::create_directory(&root).unwrap();
        let channels = Arc::new(ProjectsInMemory::default());
        Self::with_wiring(crate::application::ConversationWiring {
            step_agents: Some(channels.clone()),
            startable_agents: Some(Arc::new(OneStarts)),
            channels: Some(crate::application::ChannelsWiring {
                store: channels,
                folders: Arc::new(Made(root)),
            }),
            settings_audit: Some(Arc::new(Recorded)),
            ..Default::default()
        })
        .await
    }

    async fn team_project(&self) -> Channel {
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
    let commands = tempfile::tempdir().unwrap();
    let receipts = Arc::new(RecordStorage::new(commands.path().join("receipts")).unwrap());
    let on = OnTheKey::with_wiring(crate::application::ConversationWiring {
        commands: Some(receipts.clone()),
        ..Default::default()
    })
    .await;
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
    let tasks = Arc::new(OneTask::default());
    let on = OnTheKey::with_wiring(crate::application::ConversationWiring {
        background_tasks: Some(crate::application::BackgroundTasksWiring {
            store: tasks.clone(),
            runner: Arc::new(NothingRuns),
            matcher: Arc::new(NothingRuns),
            timer: Arc::new(Hurried(TokioTimer::new())),
        }),
        ..Default::default()
    })
    .await;
    on.bind("bind", &on.missing).await;
    on.lacks("second-model");
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("tasks");
    nessa_local_storage::create_directory(&root).unwrap();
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
    let home = tempfile::tempdir().unwrap();
    let on = OnTheKey::with_projects(home.path()).await;
    let project = on.team_project().await;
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
    let home = tempfile::tempdir().unwrap();
    let on = OnTheKey::with_projects(home.path()).await;
    let project = on.team_project().await;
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
    let home = tempfile::tempdir().unwrap();
    let on = OnTheKey::with_projects(home.path()).await;
    let teams = on.team_project().await;
    let own = on.project("own", owner().owner()).await;
    let service = &on.team.stored.service;
    assert!(service.told_steps(&own).await.is_some());
    assert_eq!(service.told_steps(&teams).await, None);
    service.shutdown().await.unwrap();
}
