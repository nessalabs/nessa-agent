use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_conversation::application::{
    ChangesAudit, ChangesAuditRecord, ConversationCaller, ConversationFuture, ConversationWiring,
    HomeBoxHold, HomeBoxes,
};
use nessa_conversation::domain::{Channel, ChannelId, PlaceBox};
use nessa_conversation_stores::conversation_test_support::RecordingSettingsAudit;
use nessa_gateway_project_files::contract_tests::{project_files_contract, ProjectFilesHarness};
use nessa_gateway_project_files::stand_ins::{KeptProjectFiles, SmallFolder};
use nessa_gateway_project_files::{FilesOfProjects, ServiceProjectFiles};
use nessa_gateway_sessions::contract_tests::{
    a_project, changes_contract, projects_contract, ChangesHarness, ProjectsHarness,
};
use nessa_gateway_sessions::stand_ins::{KeptChanges, SmallRepository, StandInProjects};
use nessa_gateway_sessions::{
    ChatChanges, FolderCopies, KeptProjects, MadeProjects, ServiceChanges, ServiceProjects,
};
use nessa_session_view::domain::ConversationId;

mod support;

use support::{new_id, person, OnDisk};

#[derive(Default)]
struct Boxes(Mutex<HashSet<String>>);

impl HomeBoxes for Boxes {
    fn hold<'a>(&'a self, box_id: &'a PlaceBox) -> ConversationFuture<'a, Option<HomeBoxHold>> {
        let known = self.0.lock().unwrap().contains(box_id.as_str());
        Box::pin(async move { Ok(known.then(|| HomeBoxHold::new(()))) })
    }
}

struct Real {
    projects: ServiceProjects,
    boxes: Arc<Boxes>,
    _kept: OnDisk,
}

impl Real {
    fn new() -> Self {
        let audit = Arc::new(RecordingSettingsAudit::default());
        let boxes = Arc::new(Boxes::default());
        let kept = OnDisk::with_wiring(ConversationWiring {
            settings_audit: Some(audit),
            home_boxes: Some(boxes.clone()),
            ..Default::default()
        });
        Self {
            projects: ServiceProjects(kept.service.clone()),
            boxes,
            _kept: kept,
        }
    }
}

impl ProjectsHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn kept(&self) -> &dyn KeptProjects {
        &self.projects
    }

    fn made(&self) -> &dyn MadeProjects {
        &self.projects
    }

    fn copies(&self) -> &dyn FolderCopies {
        &self.projects
    }

    fn put_box(&self, id: &str) {
        self.boxes.0.lock().unwrap().insert(id.to_owned());
    }

    fn put_icon(&self, project: &Channel, picture: &[u8]) {
        let folder = project.folder().path.as_path();
        std::fs::write(folder.join("icon.svg"), picture).unwrap();
    }
}

struct Fake(StandInProjects);

impl ProjectsHarness for Fake {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn kept(&self) -> &dyn KeptProjects {
        &self.0
    }

    fn made(&self) -> &dyn MadeProjects {
        &self.0
    }

    fn copies(&self) -> &dyn FolderCopies {
        &self.0
    }

    fn put_box(&self, id: &str) {
        self.0.put_box(id);
    }

    fn put_icon(&self, project: &Channel, picture: &[u8]) {
        self.0.put_icon(project.id(), picture);
        self.0.put_folder(project.id(), picture);
    }
}

#[tokio::test]
async fn spec_sessarea_061_projects_are_kept_the_same_by_the_real_service() {
    projects_contract(&Real::new()).await;
}

#[tokio::test]
async fn spec_sessarea_061_projects_are_kept_the_same_by_the_stand_in() {
    projects_contract(&Fake(StandInProjects::default())).await;
}

struct Accepting;

impl ChangesAudit for Accepting {
    fn record(&self, _: ChangesAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct RealChanges {
    changes: ServiceChanges,
    repository: Arc<SmallRepository>,
    kept: OnDisk,
}

impl RealChanges {
    fn new() -> Self {
        let repository = Arc::new(SmallRepository::default());
        let kept = OnDisk::with_wiring(ConversationWiring {
            changes_audit: Some(Arc::new(Accepting)),
            changes: Some(Arc::new(repository.service())),
            ..Default::default()
        });
        Self {
            changes: ServiceChanges(kept.service.clone()),
            repository,
            kept,
        }
    }
}

#[async_trait]
impl ChangesHarness for RealChanges {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn changes(&self) -> &dyn ChatChanges {
        &self.changes
    }

    fn repository(&self) -> &SmallRepository {
        &self.repository
    }

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId {
        self.kept.chat(owner).await
    }
}

struct FakeChanges(KeptChanges);

#[async_trait]
impl ChangesHarness for FakeChanges {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn changes(&self) -> &dyn ChatChanges {
        &self.0
    }

    fn repository(&self) -> &SmallRepository {
        &self.0.repository
    }

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId {
        let id = new_id();
        self.0.put(id.clone(), owner, false);
        id
    }
}

#[tokio::test]
async fn spec_sessarea_066_changes_are_told_the_same_by_the_real_service() {
    changes_contract(&RealChanges::new()).await;
}

#[tokio::test]
async fn spec_sessarea_066_changes_are_told_the_same_by_the_stand_in() {
    changes_contract(&FakeChanges(KeptChanges::default())).await;
}

struct RealFiles {
    files: ServiceProjectFiles,
    folder: Arc<SmallFolder>,
    kept: OnDisk,
}

impl RealFiles {
    fn new() -> Self {
        let folder = Arc::new(SmallFolder::default());
        let kept = OnDisk::with_wiring(ConversationWiring {
            settings_audit: Some(Arc::new(RecordingSettingsAudit::default())),
            project_files: Some(Arc::new(folder.service())),
            ..Default::default()
        });
        Self {
            files: ServiceProjectFiles(Some(kept.service.clone())),
            folder,
            kept,
        }
    }

    async fn make(&self, owner: &ConversationCaller) -> (ChannelId, PathBuf) {
        let projects = ServiceProjects(self.kept.service.clone());
        let whose = projects.whose(owner).unwrap();
        let asked = a_project("Notes");
        let made = projects.make(owner.clone(), whose, "make".to_owned(), asked);
        let made = made.await.unwrap();
        let folder = made.folder().path.as_path().to_path_buf();
        (made.id().clone(), folder)
    }
}

#[async_trait]
impl ProjectFilesHarness for RealFiles {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn files(&self) -> &dyn FilesOfProjects {
        &self.files
    }

    fn folder(&self) -> &SmallFolder {
        &self.folder
    }

    async fn project(&self, owner: &ConversationCaller) -> ChannelId {
        self.make(owner).await.0
    }
}

struct FakeFiles(KeptProjectFiles);

#[async_trait]
impl ProjectFilesHarness for FakeFiles {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn files(&self) -> &dyn FilesOfProjects {
        &self.0
    }

    fn folder(&self) -> &SmallFolder {
        &self.0.folder
    }

    async fn project(&self, owner: &ConversationCaller) -> ChannelId {
        let project = ChannelId::from_random([1; 10]);
        self.0.put(project.clone(), owner);
        project
    }
}

#[tokio::test]
async fn spec_sessarea_106_a_projects_files_are_told_the_same_by_the_real_service() {
    project_files_contract(&RealFiles::new()).await;
}

#[tokio::test]
async fn spec_sessarea_106_a_projects_files_are_told_the_same_by_the_stand_in() {
    project_files_contract(&FakeFiles(KeptProjectFiles::default())).await;
}

#[tokio::test]
async fn spec_sessarea_106_the_folder_read_is_the_projects_own() {
    let real = RealFiles::new();
    let owner = person("person", "read");
    let (project, folder) = real.make(&owner).await;
    real.files.branch(&owner, &project).await.unwrap();
    assert_eq!(real.folder.read_in(), [folder]);
}
