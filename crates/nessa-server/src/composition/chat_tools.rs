use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use nessa_bookmarks::application::PeoplesBookmarks;
use nessa_chat_definitions::{SkillTools, SERVER_NAME};
use nessa_conversation::application::ToldStart;
use nessa_definitions::application::Definitions;
use nessa_definitions_folders::AgentFolders;
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};
use nessa_gateway_definitions::DefinitionsArea;
use nessa_gateway_machines::agents::infrastructure::account_folder;
use nessa_sdk::acp::sessions::{McpServerList, McpServerSource, StdioMcpServer};
use nessa_sdk::sessions::SessionId;

use super::bookmark_tools::BookmarkTools;
use crate::conversation::application::ConversationService;
use crate::mcp_servers::application::BuiltInServer;

#[derive(Clone)]
pub(super) struct ChatTools {
    pub(super) bookmarks: Option<Arc<PeoplesBookmarks>>,
    pub(super) definitions: Option<Arc<Definitions>>,
    pub(super) definitions_area: Arc<DefinitionsArea>,
    bookmark_tools: Arc<BookmarkTools>,
    skill_tools: Arc<SkillTools>,
}

impl ChatTools {
    pub(super) fn open(namespace: &Path) -> Self {
        let bookmarks = super::bookmark_tools::compose(namespace);
        let definitions = definitions(namespace);
        let folders = AgentFolders::of(&std::env::vars_os().collect(), account_folder);
        Self {
            bookmark_tools: BookmarkTools::new(bookmarks.clone()),
            skill_tools: SkillTools::new(definitions.clone()),
            definitions_area: DefinitionsArea::new(definitions.clone(), Arc::new(folders)),
            bookmarks,
            definitions,
        }
    }

    pub(super) fn servers(&self) -> [Arc<dyn BuiltInServer>; 2] {
        [self.bookmark_tools.clone(), self.skill_tools.clone()]
    }

    pub(super) fn attach(&self, service: &ConversationService) {
        self.bookmark_tools.attach(service.clone());
        self.skill_tools.attach(service.clone());
    }
}

fn definitions(namespace: &Path) -> Option<Arc<Definitions>> {
    let Ok(policy) = CedarDefinitionPolicy::new() else {
        tracing::error!("saved agents and skills are off this run: their policy could not be read");
        return None;
    };
    match SqlDefinitions::open(&namespace.join("definitions.sqlite3")) {
        Ok(store) => Some(Definitions::new(
            Arc::new(store.clone()),
            Arc::new(store),
            Arc::new(policy),
        )),
        Err(error) => {
            tracing::error!(
                ?error,
                "saved agents and skills are off this run: the store could not be opened"
            );
            None
        }
    }
}

struct WithoutSkills(McpServerList);

fn without_skills(servers: &[StdioMcpServer]) -> Vec<StdioMcpServer> {
    let others = servers.iter().filter(|server| server.name != SERVER_NAME);
    others.cloned().collect()
}

impl McpServerSource for WithoutSkills {
    fn servers(&self) -> Vec<StdioMcpServer> {
        without_skills(&self.0.current())
    }

    fn servers_for<'a>(
        &'a self,
        session: &'a SessionId,
    ) -> Pin<Box<dyn Future<Output = Vec<StdioMcpServer>> + Send + 'a>> {
        Box::pin(async move {
            let opened = self.0.opened_for(Some(session)).await;
            without_skills(&opened.current())
        })
    }
}

pub(super) fn servers(all: McpServerList, saved: Option<&ToldStart>) -> McpServerList {
    if saved.is_some_and(|saved| !saved.start.skills.is_empty()) {
        return all;
    }
    McpServerList::read_from(Arc::new(WithoutSkills(all)))
}

#[cfg(test)]
#[path = "../../tests/composition/chat_tools.rs"]
mod tests;
