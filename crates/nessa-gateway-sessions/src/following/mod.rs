mod events;
mod list;
mod list_place;
mod parts;
mod project_rules;
mod trying;
mod turn;
mod view;
mod visible_route;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_sessions::methods::names::{
    PROJECTS_FOLLOW_RULES, SESSIONS_FOLLOW, SESSIONS_FOLLOW_LIST, SESSIONS_FOLLOW_VIEW,
    TURNS_FOLLOW_VIEW,
};
use nessa_contract_sessions::shapes::{
    ProjectsFollowRulesParams, SessionView, SessionsFollowListParams, SessionsFollowParams,
    SessionsFollowViewParams, TurnsFollowViewParams,
};
use nessa_conversation::application::{
    ConversationAccessPolicyEvaluator, ConversationError, ConversationService,
    GrantedConversationRead, ReadOpening, Reader, WatchCatalogue, WatchRecords, WindowFocus,
};
use nessa_gateway_follows::GatewayName;
use nessa_gateway_frame::{none_is_null, FollowAsk, OpensFollows, PerConnection, ReadyFollow};
use nessa_product_values::shapes::SessionSummary;
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_projection::CommittedCursor;
use nessa_session_view::domain::ConversationId;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::any::Any;
use std::sync::Arc;
use tokio::sync::{watch, Semaphore};

pub use events::ChatEvents;
pub use list::{ConversationList, LIST_GATHERS};
pub(super) use nessa_gateway_frame::not_admitted;
pub use nessa_gateway_frame::MOST_EVENT_READERS;
pub use project_rules::ProjectRulesFollow;
pub use turn::OneTurn;
pub use view::{ChatView, Viewer};

use events::{valid_follow_params, EventsCheck};
use project_rules::RulesCheck;
use view::ViewCheck;

async fn moved(count: &mut Option<watch::Receiver<u64>>) -> bool {
    match count {
        Some(count) => count.changed().await.is_ok(),
        None => std::future::pending().await,
    }
}

#[derive(Clone)]
pub struct LiveRoute {
    inner: Arc<dyn Any + Send + Sync>,
    eq: fn(&dyn Any, &dyn Any) -> bool,
}

impl LiveRoute {
    pub fn new<T: Eq + Send + Sync + 'static>(value: T) -> Self {
        Self {
            inner: Arc::new(value),
            eq: |left, right| {
                left.downcast_ref::<T>()
                    .zip(right.downcast_ref::<T>())
                    .is_some_and(|(a, b)| a == b)
            },
        }
    }

    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.inner.downcast_ref::<T>()
    }
}

impl PartialEq for LiveRoute {
    fn eq(&self, other: &Self) -> bool {
        (self.eq)(self.inner.as_ref(), other.inner.as_ref())
    }
}

impl Eq for LiveRoute {}

pub type FollowedView = (
    SessionView,
    Option<CommittedCursor>,
    Option<LiveRoute>,
    bool,
);
pub type FollowListScope = (
    Reader,
    PrincipalId,
    Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
);
pub type PairedGrantEntry = (String, String, u64);
pub type SharedCatalogueRows = (Vec<SessionSummary>, bool);

#[async_trait]
pub trait FollowDoor: Send + Sync {
    async fn admit_conversation(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<Option<GrantedConversationRead>, &'static str>;

    async fn may_be_copied(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<bool, ConversationError>;

    async fn read_view(
        &self,
        service: &ConversationService,
        session: &AuthenticatedSession,
        chat: &ConversationId,
        request_id: &str,
        opening: ReadOpening,
        granted: Option<&GrantedConversationRead>,
    ) -> Result<FollowedView, ConversationError>;

    fn shared_chat_changes(&self) -> Option<watch::Receiver<u64>>;

    fn live_record_changes(&self) -> Option<watch::Receiver<u64>>;

    fn hold_live_record(&self, selection: LiveRoute) -> Option<Box<dyn Send + 'static>>;

    async fn admit_list(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<FollowListScope, &'static str>;

    async fn admit_rules(&self, session: &AuthenticatedSession) -> Result<(), &'static str>;

    fn access_policy_built_from(&self) -> String;

    async fn paired_grant_reach(
        &self,
        receiver_id: &str,
    ) -> Result<Option<Vec<PairedGrantEntry>>, ConversationError>;

    async fn sees_shared_catalogue(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<bool, ConversationError>;

    async fn list_shared(&self, archived: bool) -> Result<SharedCatalogueRows, ConversationError>;
}

pub struct SessionFollows {
    pub door: Arc<dyn FollowDoor>,
    pub service: Option<Arc<ConversationService>>,
    pub record_watches: Option<Arc<dyn WatchRecords>>,
    pub catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
    pub follow_name: Arc<GatewayName>,
    pub view_clock: Arc<dyn Clock>,
    pub focus: Arc<PerConnection<WindowFocus>>,
    pub event_readers: Arc<PerConnection<Semaphore>>,
}

impl SessionFollows {
    pub fn view(&self, conversation: ConversationId, focus: Option<&WindowFocus>) -> ChatView {
        ChatView::new(
            self.door.clone(),
            self.service.as_ref(),
            self.record_watches.as_ref(),
            self.follow_name.clone(),
            conversation,
            focus,
        )
    }

    pub fn events(
        &self,
        conversation: ConversationId,
        asked: &SessionsFollowParams,
        readers: &Arc<Semaphore>,
    ) -> Option<ChatEvents> {
        ChatEvents::new(
            self.service.clone(),
            self.record_watches.as_ref(),
            conversation,
            asked,
            readers,
        )
    }

    pub fn list(&self, follow_id: &str, archived: bool) -> ConversationList {
        ConversationList::new(
            self.door.clone(),
            self.service.clone(),
            self.record_watches.clone(),
            self.catalogue_watches.clone(),
            self.view_clock.clone(),
            follow_id,
            archived,
        )
    }

    pub fn turn(&self, conversation: ConversationId, turn: String) -> OneTurn {
        OneTurn::new(
            self.service.as_ref(),
            self.record_watches.as_ref(),
            conversation,
            turn,
        )
    }

    pub fn project_rules(&self) -> ProjectRulesFollow {
        ProjectRulesFollow::new(self.service.clone())
    }
}

impl OpensFollows for SessionFollows {
    fn methods(&self) -> &'static [&'static str] {
        &[
            PROJECTS_FOLLOW_RULES,
            SESSIONS_FOLLOW,
            SESSIONS_FOLLOW_LIST,
            SESSIONS_FOLLOW_VIEW,
            TURNS_FOLLOW_VIEW,
        ]
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        match ask.method {
            PROJECTS_FOLLOW_RULES => {
                let follow: ProjectsFollowRulesParams = decode_params(&ask.params)?;
                let source = self.project_rules();
                let check = RulesCheck {
                    door: self.door.clone(),
                };
                Ok(ReadyFollow::guarded(follow.follow_id, None, source, check))
            }
            SESSIONS_FOLLOW_LIST => {
                none_is_null(&ask.params, &["after", "archived"])?;
                let follow: SessionsFollowListParams = decode_params(&ask.params)?;
                let archived = follow.archived.unwrap_or(false);
                let source = self.list(&follow.follow_id, archived);
                Ok(ReadyFollow::new(follow.follow_id, follow.after, source))
            }
            SESSIONS_FOLLOW_VIEW => {
                let follow: SessionsFollowViewParams = decode_params(&ask.params)?;
                let conversation = conversation_id(&follow.session_id)?;
                let focus = self.focus.find(ask.connection);
                let source = self.view(conversation.clone(), focus.as_deref());
                let check = ViewCheck {
                    door: self.door.clone(),
                    service: self.service.clone(),
                    conversation,
                };
                Ok(ReadyFollow::guarded(follow.follow_id, None, source, check))
            }
            SESSIONS_FOLLOW => {
                none_is_null(&ask.params, &["after", "from", "kinds"])?;
                let follow: SessionsFollowParams = decode_params(&ask.params)?;
                let conversation = conversation_id(&follow.session_id)?;
                if !valid_follow_params(&follow) {
                    return Err(SharedRefusal::InvalidRequest.code());
                }
                let readers = self
                    .event_readers
                    .find(ask.connection)
                    .ok_or_else(|| SharedRefusal::Unavailable.code())?;
                let source = self
                    .events(conversation.clone(), &follow, &readers)
                    .ok_or_else(|| SharedRefusal::InvalidRequest.code())?;
                let check = EventsCheck {
                    door: self.door.clone(),
                    service: self.service.clone(),
                    conversation,
                    follow_id: follow.follow_id.clone(),
                };
                Ok(ReadyFollow::guarded(
                    follow.follow_id,
                    follow.after,
                    source,
                    check,
                ))
            }
            TURNS_FOLLOW_VIEW => {
                let follow: TurnsFollowViewParams = decode_params(&ask.params)?;
                let conversation = conversation_id(&follow.session_id)?;
                let source = self.turn(conversation.clone(), follow.turn_id);
                let check = EventsCheck {
                    door: self.door.clone(),
                    service: self.service.clone(),
                    conversation,
                    follow_id: follow.follow_id.clone(),
                };
                Ok(ReadyFollow::guarded(follow.follow_id, None, source, check))
            }
            _ => Err(SharedRefusal::NotSupported.code()),
        }
    }
}

fn decode_params<T: DeserializeOwned>(params: &Value) -> Result<T, &'static str> {
    serde_json::from_value(params.clone()).map_err(|_| SharedRefusal::InvalidRequest.code())
}

fn conversation_id(raw: &str) -> Result<ConversationId, &'static str> {
    ConversationId::new(raw).map_err(|_| SharedRefusal::InvalidRequest.code())
}
