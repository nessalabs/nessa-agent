use crate::application::{
    ChannelFolders, ChannelStore, ConversationFuture, FolderRefusal, OwnerTransfer, PlaceWrite,
};
use crate::domain::{
    Channel, ChannelDefaults, ChannelId, ChannelParts, ChannelPath, ChannelPlace, ChannelSwitch,
    ChannelTwin, PlaceBox,
};
use nessa_auth_ports::{application::owner_moves::OwnerMoving, domain::Owner};
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use std::{collections::HashMap, path::PathBuf, sync::Mutex};

pub(in crate::application) struct FoldersMadeIn(pub(in crate::application) PathBuf);

impl ChannelFolders for FoldersMadeIn {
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
    .with_own_branches(project.own_branches())
}

#[derive(Default)]
pub(in crate::application) struct ProjectsInMemory {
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
    fn folders_used(&self) -> ConversationFuture<'_, Vec<std::path::PathBuf>> {
        let projects = self.projects.lock().unwrap();
        let folders = projects.iter().map(|each| each.folder().path.as_path());
        let folders = folders.map(std::path::Path::to_path_buf).collect();
        Box::pin(async { Ok(folders) })
    }
    fn forget(&self, _: &ConversationId) -> ConversationFuture<'_, ()> {
        unreachable!("no chat is deleted here")
    }
    fn remove(&self, _: &ChannelId) -> ConversationFuture<'_, bool> {
        unreachable!("no project is deleted here")
    }
    fn set_switch(
        &self,
        id: &ChannelId,
        switch: ChannelSwitch,
        on: bool,
    ) -> ConversationFuture<'_, Option<Channel>> {
        let mut projects = self.projects.lock().unwrap();
        let found = projects.iter_mut().find(|each| each.id() == id);
        let changed = found.map(|each| {
            *each = match switch {
                ChannelSwitch::Coordinator => each.with_coordinator_on(on),
                ChannelSwitch::OwnBranches => each.with_own_branches(on),
            };
            each.clone()
        });
        Box::pin(async { Ok(changed) })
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
