use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_auth::application::app_credential::APP_PRINCIPAL_PREFIX;
use nessa_auth::domain::{Owner, OwnerRef, PrincipalId};
use nessa_contract_sessions::shapes::ProjectIcon;
use nessa_conversation::application::{
    ChannelError, ChannelListing, ConversationCaller, ConversationService, CopyRefusal,
    DefaultChannel, FolderPack, FolderRefusal, PlacedChannel, SeedChunk, SeedState,
};
use nessa_conversation::domain::{
    Channel, ChannelFolder, ChannelId, ChannelParts, ChannelPath, ChannelPlace, ChannelRequest,
    ChannelTwin, DefaultCoordinator, COPY_CHUNK_BYTES,
};
use nessa_issues::application::{
    GithubSource, RunnerState, SourceKind, SourceRefused, SourceState, SourceView,
};
use nessa_issues::domain::GithubRepo;
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::{AgentId, AgentRegistry};
use tokio::sync::Mutex as Turns;

use super::BookFault;
use crate::projects::{
    FitIcon, FolderCopies, IssueOrigins, KeptProjects, MadeProjects, NotDone, Turn,
};

pub const OFFERED_MODEL: &str = "test-model";

pub fn offered_agent() -> AgentId {
    let first = AgentRegistry::compiled().ids().next();
    first.expect("a compiled agent")
}

const WORKSPACE: &str = "/workspace";
const DEFAULT_COORDINATOR: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

#[derive(Debug, Default)]
struct Kept {
    projects: Vec<Channel>,
    places: HashMap<(Owner, ChannelId), ChannelPlace>,
    without_coordinator: HashSet<Owner>,
    boxes: HashSet<String>,
    icons: HashMap<ChannelId, Vec<u8>>,
    folders: HashMap<ChannelId, Vec<u8>>,
    packs: HashMap<ChannelId, (String, Vec<u8>)>,
    seeds: HashMap<ChannelId, Vec<u8>>,
    seeded: HashSet<ChannelId>,
    refuses: Option<ChannelError>,
    fault: Option<BookFault>,
    place_is_lost: bool,
    changed_by: Vec<ConversationCaller>,
    offers_no_agent: bool,
}

#[derive(Debug, Default)]
pub struct StandInProjects(Mutex<Kept>);

fn is_a_digest(text: &str) -> bool {
    let hex = text.strip_prefix("sha256:").unwrap_or_default();
    hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("sha256:{:064x}", hasher.finish())
}

fn whose(by: &ConversationCaller) -> Owner {
    let caller = by.answerer();
    let app = caller.as_str().strip_prefix(APP_PRINCIPAL_PREFIX);
    let person = app.and_then(|app| app.split(':').next());
    let person = person.and_then(|person| PrincipalId::new(person).ok());
    Owner::person(
        by.organization_id.clone(),
        person.unwrap_or_else(|| caller.clone()),
    )
}

impl Kept {
    fn offers(&self, agent: AgentId) -> bool {
        !self.offers_no_agent && agent == offered_agent()
    }

    fn fails(&mut self) -> Result<(), ChannelError> {
        if let Some(why) = self.refuses.take() {
            return Err(why);
        }
        match self.fault.take_if(|fault| *fault == BookFault::Breaks) {
            Some(_) => Err(ChannelError::Storage),
            None => Ok(()),
        }
    }

    fn told<T>(&mut self, by: &ConversationCaller, done: T) -> Result<T, NotDone> {
        self.changed_by.push(by.clone());
        match self.fault.take() {
            Some(_) => Err(ChannelError::Storage.into()),
            None => Ok(done),
        }
    }

    fn mine(&self, by: &ConversationCaller, id: &ChannelId) -> Result<usize, ChannelError> {
        let owner = whose(by);
        let mut projects = self.projects.iter();
        projects
            .position(|project| project.id() == id && project.owner() == &owner)
            .ok_or(ChannelError::Forbidden)
    }

    fn place(&self, owner: &Owner, id: &ChannelId) -> ChannelPlace {
        let kept = self.places.get(&(owner.clone(), id.clone()));
        kept.cloned().unwrap_or_default()
    }

    fn default_of(&self, owner: &Owner) -> DefaultChannel {
        let coordinator = ConversationId::new(DEFAULT_COORDINATOR).expect("an id");
        let on = !self.without_coordinator.contains(owner);
        DefaultChannel {
            folder: WORKSPACE.to_owned(),
            coordinator: Some(DefaultCoordinator::new(coordinator, on)),
            place: self.place(owner, &ChannelId::default_channel()),
        }
    }

    fn placed(&self, at: usize) -> PlacedChannel {
        let project = self.projects[at].clone();
        let place = self.place(project.owner(), project.id());
        PlacedChannel::Made(Box::new(project), place)
    }

    fn copied(&self, by: &ConversationCaller, id: &ChannelId) -> Result<(), ChannelError> {
        if id.is_default() {
            return Ok(());
        }
        self.mine(by, id).map(|_| ())
    }

    fn receive(&mut self, id: &ChannelId, part: SeedChunk) -> Result<SeedState, ChannelError> {
        let fits = part.size > 0 && part.data.len() <= COPY_CHUNK_BYTES;
        if !fits || !is_a_digest(&part.digest) {
            return Err(ChannelError::Copy(CopyRefusal::Invalid));
        }
        if self.seeded.contains(id) {
            return Ok(SeedState::Seeded);
        }
        let staged = self.seeds.entry(id.clone()).or_default();
        let received = staged.len() as u64;
        if part.offset != received || received + part.data.len() as u64 > part.size {
            return Ok(SeedState::Receiving { received });
        }
        staged.extend(part.data);
        let received = staged.len() as u64;
        if received < part.size {
            return Ok(SeedState::Receiving { received });
        }
        let whole = self.seeds.remove(id).unwrap_or_default();
        if digest(&whole) != part.digest {
            return Err(ChannelError::Copy(CopyRefusal::Mismatch));
        }
        self.folders.insert(id.clone(), whole);
        self.seeded.insert(id.clone());
        Ok(SeedState::Seeded)
    }
}

impl StandInProjects {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put_box(&self, id: &str) {
        self.kept().boxes.insert(id.to_owned());
    }

    pub fn put_icon(&self, project: &ChannelId, bytes: &[u8]) {
        self.kept().icons.insert(project.clone(), bytes.to_vec());
    }

    pub fn put_folder(&self, project: &ChannelId, bytes: &[u8]) {
        self.kept().folders.insert(project.clone(), bytes.to_vec());
    }

    pub fn refuse(&self, why: ChannelError) {
        self.kept().refuses = Some(why);
    }

    pub fn next(&self, fault: BookFault) {
        self.kept().fault = Some(fault);
    }

    pub fn stop_offering_agents(&self) {
        self.kept().offers_no_agent = true;
    }

    pub fn lose_the_place(&self) {
        self.kept().place_is_lost = true;
    }

    pub fn projects(&self) -> Vec<Channel> {
        self.kept().projects.clone()
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        self.kept().changed_by.clone()
    }
}

#[async_trait]
impl KeptProjects for StandInProjects {
    fn whose(&self, by: &ConversationCaller) -> Result<Owner, NotDone> {
        Ok(whose(by))
    }

    async fn list(&self, by: &ConversationCaller) -> Result<ChannelListing, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        let owner = whose(by);
        let mine = |project: &&Channel| project.owner() == &owner;
        let channels: Vec<Channel> = kept.projects.iter().filter(mine).cloned().collect();
        let places = channels
            .iter()
            .map(|project| (project.id().clone(), kept.place(&owner, project.id())))
            .collect();
        Ok(ChannelListing {
            default: Some(kept.default_of(&owner)),
            channels,
            places,
        })
    }

    async fn icon(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        fit: FitIcon,
    ) -> Result<Option<ProjectIcon>, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        kept.copied(by, project)?;
        Ok(kept.icons.get(project).cloned().and_then(fit))
    }

    async fn set_coordinator(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        on: bool,
    ) -> Result<PlacedChannel, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        if project.is_default() {
            let owner = whose(by);
            if on {
                kept.without_coordinator.remove(&owner);
            } else {
                kept.without_coordinator.insert(owner.clone());
            }
            let default = PlacedChannel::Default(kept.default_of(&owner));
            return kept.told(by, default);
        }
        let at = kept.mine(by, project)?;
        kept.projects[at] = kept.projects[at].with_coordinator_on(on);
        let placed = kept.placed(at);
        kept.told(by, placed)
    }

    async fn set_defaults(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<PlacedChannel, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        let at = kept.mine(by, project)?;
        if !kept.offers(agent) {
            return Err(ChannelError::InvalidInput.into());
        }
        let project = kept.projects[at].clone();
        let mut defaults = project.defaults().clone();
        (defaults.agent, defaults.model) = (agent, model);
        let parts = ChannelParts {
            name: project.name().clone(),
            folder: project.folder().clone(),
            defaults,
            notes: project.notes().clone(),
            resources: project.resources().clone(),
        };
        let changed = Channel::new(
            project.id().clone(),
            project.owner().clone(),
            parts,
            project.request_id().to_owned(),
            project.created_at_ms(),
        );
        kept.projects[at] = changed
            .map_err(|_| ChannelError::InvalidInput)?
            .with_coordinator_on(project.coordinator_on())
            .with_twin_of(project.twin_of().cloned());
        let placed = kept.placed(at);
        kept.told(by, placed)
    }

    async fn set_home(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> Result<PlacedChannel, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        let owner = whose(by);
        let at = match project.is_default() {
            true => None,
            false => Some(kept.mine(by, project)?),
        };
        let current = kept.place(&owner, project);
        if current.version() != expected_version {
            return Err(ChannelError::PlaceChanged.into());
        }
        if home
            .as_ref()
            .is_some_and(|twin| !kept.boxes.contains(twin.box_id().as_str()))
        {
            return Err(ChannelError::BoxNotFound.into());
        }
        let place = current.homed(home.as_ref());
        let place = place.map_err(|_| ChannelError::InvalidInput)?;
        kept.places.insert((owner.clone(), project.clone()), place);
        let placed = match at {
            Some(at) => kept.placed(at),
            None => PlacedChannel::Default(kept.default_of(&owner)),
        };
        kept.told(by, placed)
    }
}

#[async_trait]
impl MadeProjects for StandInProjects {
    fn id(&self, by: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId {
        ConversationService::channel_id(by, owner, request_id)
    }

    fn offers(&self, agent: AgentId) -> bool {
        self.kept().offers(agent)
    }

    async fn made_before(
        &self,
        by: &ConversationCaller,
        owner: &Owner,
        request_id: &str,
    ) -> Result<bool, NotDone> {
        let id = ConversationService::channel_id(by, owner, request_id);
        let kept = self.kept();
        Ok(kept.projects.iter().any(|project| project.id() == &id))
    }

    async fn make(
        &self,
        by: ConversationCaller,
        owner: Owner,
        request_id: String,
        asked: ChannelRequest,
    ) -> Result<Channel, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        if matches!(owner.subject(), OwnerRef::Person(_)) && owner != whose(&by) {
            return Err(ChannelError::Forbidden.into());
        }
        let id = ConversationService::channel_id(&by, &owner, &request_id);
        if let Some(made) = kept.projects.iter().find(|project| project.id() == &id) {
            return match made.made_of(&asked) {
                true => Ok(made.clone()),
                false => Err(ChannelError::RequestConflict.into()),
            };
        }
        if !kept.offers(asked.defaults.agent) {
            return Err(ChannelError::InvalidInput.into());
        }
        let folder = match asked.folder {
            Some(path) if path.as_str().ends_with("missing") => {
                return Err(ChannelError::Folder(FolderRefusal::NotFound).into());
            }
            Some(path) => ChannelFolder { path, made: false },
            None => ChannelFolder {
                path: ChannelPath::new(PathBuf::from(format!("/projects/{id}")))
                    .map_err(|_| ChannelError::Storage)?,
                made: true,
            },
        };
        let parts = ChannelParts {
            name: asked.name,
            folder,
            defaults: asked.defaults,
            notes: asked.notes,
            resources: asked.resources,
        };
        let project = Channel::new(id, owner, parts, request_id, 1);
        let project = project
            .map_err(|_| ChannelError::InvalidInput)?
            .with_coordinator_on(asked.coordinator_on)
            .with_twin_of(asked.twin_of);
        kept.projects.push(project.clone());
        kept.told(&by, project)
    }

    async fn place_of(&self, project: &Channel) -> Result<ChannelPlace, NotDone> {
        let mut kept = self.kept();
        if std::mem::take(&mut kept.place_is_lost) {
            return Err(ChannelError::Storage.into());
        }
        Ok(kept.place(project.owner(), project.id()))
    }
}

#[async_trait]
impl FolderCopies for StandInProjects {
    async fn pack(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<FolderPack, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        kept.copied(by, project)?;
        let bytes = kept.folders.get(project).cloned().unwrap_or_default();
        let pack = FolderPack {
            size: bytes.len() as u64,
            digest: digest(&bytes),
            history: false,
        };
        let packed = (pack.digest.clone(), bytes);
        kept.packs.insert(project.clone(), packed);
        kept.told(by, pack)
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        digest: String,
        offset: u64,
    ) -> Result<Vec<u8>, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        kept.copied(by, project)?;
        if !is_a_digest(&digest) {
            return Err(ChannelError::Copy(CopyRefusal::Invalid).into());
        }
        let pack = kept.packs.get(project);
        let pack = pack.filter(|(packed, _)| packed == &digest);
        let (_, bytes) = pack.ok_or(ChannelError::Copy(CopyRefusal::Gone))?;
        let from = usize::try_from(offset).ok();
        let rest = from.and_then(|from| bytes.get(from..));
        let rest = rest.ok_or(ChannelError::Copy(CopyRefusal::Invalid))?;
        Ok(rest[..rest.len().min(COPY_CHUNK_BYTES)].to_vec())
    }

    async fn seed(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        part: SeedChunk,
    ) -> Result<SeedState, NotDone> {
        let mut kept = self.kept();
        kept.fails()?;
        if project.is_default() {
            return Err(ChannelError::InvalidInput.into());
        }
        let at = kept.mine(by, project)?;
        let twin = &kept.projects[at];
        if twin.twin_of().is_none() || !twin.folder().made {
            return Err(ChannelError::InvalidInput.into());
        }
        let state = kept.receive(project, part)?;
        kept.told(by, state)
    }
}

pub const REPOSITORY_ID: u64 = 7;

#[derive(Debug, Default)]
struct Origins {
    kept: HashMap<ChannelId, (SourceKind, SourceState)>,
    refuses: Option<SourceRefused>,
    holds_on: bool,
}

#[derive(Debug, Default)]
pub struct KeptIssueOrigins {
    origins: Mutex<Origins>,
    turns: Arc<Turns<()>>,
}

impl KeptIssueOrigins {
    fn origins(&self) -> MutexGuard<'_, Origins> {
        self.origins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn refuse(&self, why: SourceRefused) {
        self.origins().refuses = Some(why);
    }

    pub fn hold_on(&self) {
        self.origins().holds_on = true;
    }

    pub fn state(&self, project: &ChannelId) -> Option<SourceState> {
        self.origins().kept.get(project).map(|(_, state)| *state)
    }

    pub fn turn_is_free(&self) -> bool {
        self.turns.try_lock().is_ok()
    }
}

#[async_trait]
impl IssueOrigins for KeptIssueOrigins {
    async fn turn(&self, _: &Owner, _: &ChannelId) -> Option<Turn> {
        Some(Box::new(self.turns.clone().lock_owned().await))
    }

    async fn set_aside(
        &self,
        _: &Owner,
        project: &ChannelId,
        repository: &GithubRepo,
    ) -> Result<SourceKind, SourceRefused> {
        let mut origins = self.origins();
        if let Some(why) = origins.refuses.take() {
            return Err(why);
        }
        let kind = SourceKind::Github(GithubSource {
            repo_id: REPOSITORY_ID,
            name: repository.clone(),
        });
        if let Some((armed, SourceState::Armed)) = origins.kept.get(project) {
            return Ok(armed.clone());
        }
        let pending = (kind.clone(), SourceState::Pending);
        origins.kept.insert(project.clone(), pending);
        Ok(kind)
    }

    async fn let_go(&self, _: &Owner, project: &ChannelId) -> Result<(), SourceRefused> {
        let mut origins = self.origins();
        if origins.holds_on {
            return Err(SourceRefused::Unavailable);
        }
        let pending = |state| state == SourceState::Pending;
        if origins
            .kept
            .get(project)
            .is_some_and(|kept| pending(kept.1))
        {
            origins.kept.remove(project);
        }
        Ok(())
    }

    async fn arm(
        &self,
        owner: &Owner,
        project: &ChannelId,
        kind: SourceKind,
    ) -> Option<SourceView> {
        {
            let mut origins = self.origins();
            let kept = origins.kept.get(project).map(|kept| kept.1);
            if kept != Some(SourceState::Armed) {
                let armed = (kind, SourceState::Armed);
                origins.kept.insert(project.clone(), armed);
            }
        }
        self.view(owner, project).await
    }

    async fn view(&self, _: &Owner, project: &ChannelId) -> Option<SourceView> {
        let origins = self.origins();
        let none = (SourceKind::Nessa, SourceState::Armed);
        let (kind, state) = origins.kept.get(project).cloned().unwrap_or(none);
        Some(SourceView {
            kind,
            state,
            runner: RunnerState::Idle,
            row: None,
        })
    }
}
