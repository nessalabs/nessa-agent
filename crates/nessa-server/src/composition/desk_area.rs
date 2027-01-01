use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_bookmarks::application::PeoplesBookmarks;
use nessa_contract_desk::shapes::WebhookStatus;
use nessa_conversation::application::{
    BrowserAgentFeed, ConversationCaller, ConversationError, ConversationService, Drain,
    TerminalOrigin, TerminalPlace,
};
use nessa_conversation::domain::ChannelId;
use nessa_device_pairing::application::LinkingSwitch;
use nessa_device_pairing::tunnel::application::TunnelView;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_apis::ApisArea;
use nessa_gateway_databases::{CopiesOfChats, DatabasesArea};
use nessa_gateway_desk::previews::{PreviewArea, Previews};
use nessa_gateway_desk::terminal::{TerminalHost, TerminalHub};
use nessa_gateway_desk::{
    AboutThisGateway, AgentTabActivity, AgentTabsFeed, AgentTabsFollow, AutoContinueArea,
    BookmarksArea, BrowserPagesArea, ChatWork, GatewayArea, LocalPagesArea, NoPlace, NoProject,
    ReferencesArea, RemindersArea, RunningChats, SeesProjects, StartsIn, TerminalPlaces,
    TerminalsArea, WindowsArea,
};
use nessa_gateway_follows::Woken;
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_readers::{FoldersOfChats, NoFolder};
use nessa_gateway_services::{MayNot, MayOpenTerminals, ServicesArea};
use nessa_local_pages::{LoopbackPages, ThisProcess};
use nessa_protocol::clock::Clock;
use nessa_protocol::relay::RelayAddress;
use nessa_reminders::PeoplesReminders;
use nessa_session_view::domain::ConversationId;
use nessa_timer::SystemWallClock;

use super::auto_continue::ChatsAutoContinue;
use super::project_tools::ProjectTools;
use super::references::ReadableChats;
use super::windows::ChatWindows;
use crate::webhooks::infrastructure::WebhookRuntime;

pub(super) struct Desk {
    pub(super) terminals: Arc<TerminalsArea>,
    pub(super) windows: Arc<WindowsArea>,
    pub(super) local_pages: Arc<LocalPagesArea>,
    pub(super) browser_pages: Arc<BrowserPagesArea>,
    pub(super) agent_tabs: Arc<AgentTabsFollow>,
    pub(super) routes: Routes,
    pub(super) at_work: DeskAtWork,
}

pub(super) struct DeskAtWork {
    pub(super) hub: Arc<TerminalHub>,
    pub(super) previews: Arc<Previews>,
}

pub(super) fn desk(
    product: &ProductRouteState,
    linking: LinkingSwitch,
    hub: Option<Arc<TerminalHub>>,
    host: Arc<dyn TerminalHost>,
    webhooks: Option<Arc<WebhookRuntime>>,
    (bookmarks, reminders): (Option<Arc<PeoplesBookmarks>>, Option<Arc<PeoplesReminders>>),
    project_tools: ProjectTools,
) -> Desk {
    let hub = hub.unwrap_or_else(|| TerminalHub::new(None, Arc::new(SystemWallClock)));
    let chats = product.conversation.service.clone();
    let about = ThisGateway {
        clock: product.uptime_clock.clone(),
        webhooks,
        tunnel: product.linking.tunnel.clone(),
        relay: product.linking.relay.clone(),
        linking,
    };
    let auto_continue = AutoContinueArea::new(Arc::new(ChatsAutoContinue {
        chats: chats.clone(),
        access: product.access.clone(),
        clock: product.clock.clone(),
        gateway: product.gateway.clone(),
    }));
    let previews = super::previews::previews(product);
    let work = Arc::new(Chats(chats.clone()));
    let copies = chats.clone().map(|chats| chats as Arc<dyn CopiesOfChats>);
    let gateway = GatewayArea::new(Arc::new(about), work.clone(), hub.clone());
    let readable = Arc::new(ReadableChats(chats.clone()));
    let windows = WindowsArea::new(Arc::new(ChatWindows(chats)));
    let browser_pages = BrowserPagesArea::new(work.clone());
    let pages = Arc::new(LoopbackPages::new(Arc::new(ThisProcess)));
    let local_pages = LocalPagesArea::new(pages, work.clone());
    let terminals = TerminalsArea::new(hub.clone(), host, work.clone());
    let found = project_tools.found_servers;
    let services = ServicesArea::new(project_tools.services, work.clone(), found, work.clone());
    Desk {
        routes: terminals
            .routes()
            .join(gateway.routes())
            .join(auto_continue.routes())
            .join(windows.routes())
            .join(ReferencesArea::new(readable.clone()).routes())
            .join(local_pages.routes())
            .join(browser_pages.routes())
            .join(services.routes())
            .join(DatabasesArea::new(project_tools.databases, work.clone(), copies).routes())
            .join(ApisArea::new(project_tools.apis, work.clone()).routes())
            .join(BookmarksArea::new(bookmarks).routes())
            .join(RemindersArea::new(reminders, readable).routes())
            .join(PreviewArea::new(previews.clone()).routes()),
        at_work: DeskAtWork { hub, previews },
        terminals,
        windows,
        local_pages,
        browser_pages,
        agent_tabs: Arc::new(AgentTabsFollow::new(Some(work))),
    }
}

struct ThisGateway {
    clock: Arc<dyn Clock>,
    webhooks: Option<Arc<WebhookRuntime>>,
    tunnel: Option<TunnelView>,
    relay: Option<RelayAddress>,
    linking: LinkingSwitch,
}

impl AboutThisGateway for ThisGateway {
    fn up_for_ms(&self) -> u64 {
        self.clock.elapsed_ms()
    }

    fn webhooks(&self) -> Option<WebhookStatus> {
        self.webhooks.as_ref().map(|runtime| runtime.status())
    }

    fn tunnel(&self) -> Option<String> {
        let address = self.tunnel.as_ref()?.address()?;
        Some(address.into())
    }

    fn relay(&self) -> Option<String> {
        self.relay
            .as_ref()
            .filter(|_| self.linking.is_on())
            .map(|relay| relay.as_str().to_owned())
    }
}

struct Chats(Option<Arc<ConversationService>>);

#[async_trait]
impl RunningChats for Chats {
    async fn work(&self) -> ChatWork {
        let Some(chats) = &self.0 else {
            return ChatWork::default();
        };
        let now = chats.activity().await;
        ChatWork {
            running: now.running_conversations,
            commands: now.background_commands,
            app_calls: now.app_calls,
        }
    }

    async fn close_if_idle(&self, wait: Duration) -> bool {
        match &self.0 {
            Some(chats) => matches!(chats.drain(wait).await, Drain::Drained),
            None => true,
        }
    }

    fn reopen(&self) {
        if let Some(chats) = &self.0 {
            chats.reopen();
        }
    }
}

#[async_trait]
impl SeesProjects for Chats {
    async fn may_see(&self, caller: &Caller, project: &str) -> Result<(), NoProject> {
        let chats = self.0.as_ref().ok_or(NoProject::Unavailable)?;
        let asks = ConversationCaller::signed_in(caller.session(), caller.frame().to_owned());
        match chats.admits_project_read(&asks, project).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(NoProject::NotFound),
            Err(_) => Err(NoProject::Unavailable),
        }
    }
}

#[async_trait]
impl TerminalPlaces for Chats {
    async fn folder(
        &self,
        caller: &Caller,
        request_id: &str,
        starts_in: StartsIn,
    ) -> Result<PathBuf, NoPlace> {
        let chats = self.0.as_ref().ok_or(NoPlace::Unavailable)?;
        let origin = match starts_in {
            StartsIn::Channel(None) => TerminalOrigin::Channel(None),
            StartsIn::Channel(Some(channel)) => {
                let channel = ChannelId::new(&channel).map_err(|_| NoPlace::Unreadable)?;
                TerminalOrigin::Channel(Some(channel))
            }
            StartsIn::Conversation(conversation) => TerminalOrigin::Conversation(conversation),
        };
        let asks = terminal_caller(caller, request_id);
        match chats.terminal_place(&asks, &origin).await {
            Ok(TerminalPlace::Here { folder }) => Ok(folder),
            Err(ConversationError::ChannelNotFound) => Err(NoPlace::ChannelNotFound),
            Err(ConversationError::NotFound) => Err(NoPlace::ConversationNotFound),
            Err(_) => Err(NoPlace::Unavailable),
        }
    }
}

fn terminal_caller(caller: &Caller, request_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: caller.organization().clone(),
        principal_id: caller.principal().clone(),
        surface_id: caller.credential().as_str().to_owned(),
        action_id: request_id.to_owned(),
        person: None,
    }
}

#[async_trait]
impl FoldersOfChats for Chats {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        request_id: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        let chats = self.0.as_ref().ok_or(NoFolder::Unavailable)?;
        let asks = terminal_caller(caller, request_id);
        let origin = TerminalOrigin::Conversation(chat.clone());
        match chats.terminal_place(&asks, &origin).await {
            Ok(TerminalPlace::Here { folder }) => Ok(folder),
            Err(ConversationError::EnvironmentNotConfigured) => Err(NoFolder::ChatIsElsewhere),
            Err(ConversationError::NotFound) => Err(NoFolder::NoSuchChat),
            Err(_) => Err(NoFolder::Unavailable),
        }
    }
}

#[async_trait]
impl MayOpenTerminals for Chats {
    async fn in_chat(
        &self,
        caller: &Caller,
        request_id: &str,
        chat: &ConversationId,
    ) -> Result<(), MayNot> {
        let chats = self.0.as_ref().ok_or(MayNot::Unavailable)?;
        let asks = terminal_caller(caller, request_id);
        match chats.may_open_terminals_in(&asks, chat).await {
            Ok(()) => Ok(()),
            Err(ConversationError::NotFound) => Err(MayNot::NoSuchChat),
            Err(_) => Err(MayNot::Unavailable),
        }
    }
}

impl AgentTabActivity for Chats {
    fn watch(&self) -> Option<Box<dyn AgentTabsFeed>> {
        let feed = self.0.as_ref()?.subscribe_browser_agent()?;
        Some(Box::new(BrowserAgentTabsFeed(feed)))
    }
}

struct BrowserAgentTabsFeed(BrowserAgentFeed);

#[async_trait]
impl AgentTabsFeed for BrowserAgentTabsFeed {
    async fn changed(&mut self) -> Woken {
        if self.0.changed().await {
            Woken::Changed
        } else {
            Woken::Closed
        }
    }

    fn active_tabs(&self) -> Vec<String> {
        self.0.active_tabs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_device_pairing::tunnel::application::{TunnelFailure, TunnelStatus};
    use nessa_protocol::tunnel::TunnelAddress;
    use tokio::sync::watch;

    struct JustStarted;

    impl Clock for JustStarted {
        fn elapsed_ms(&self) -> u64 {
            0
        }
    }

    #[test]
    fn the_tunnel_is_named_only_while_it_is_ready() {
        let (status, watching) = watch::channel(TunnelStatus::Starting);
        let about = ThisGateway {
            clock: Arc::new(JustStarted),
            webhooks: None,
            tunnel: Some(TunnelView { status: watching }),
            relay: None,
            linking: LinkingSwitch::new(false),
        };
        assert_eq!(about.tunnel(), None);
        let address = "https://a-b.trycloudflare.com";
        let ready = TunnelAddress::try_from(address.to_owned()).unwrap();
        status.send_replace(TunnelStatus::Ready(ready));
        assert_eq!(about.tunnel().as_deref(), Some(address));
        status.send_replace(TunnelStatus::Failed(TunnelFailure::NotReady));
        assert_eq!(about.tunnel(), None);
    }
}
