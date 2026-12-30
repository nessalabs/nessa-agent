use super::live_changes::LiveChangePublisher;
use super::mcp_apps::{
    ContextDrop, DroppedContexts, McpAppAuditPhase, McpAppAuditRecord, McpAppInitiator, McpAppRef,
    McpAppWithdrawal,
};
use super::service::AwaitedReview;
use crate::domain::BrowserTool;
use nessa_agent_domain::agent_execution::permissions::MAX_OPEN_REVIEWS;
use nessa_agent_domain::agent_execution::prompts::{AppModelContext, UserMessage};
use nessa_product_values::limits::MCP_APP_REVIEW_DEADLINE_MS;
use nessa_projection::{permission_option, review_entry, MAX_LISTED_REVIEWS};
use nessa_session_view::view::{
    ConversationBrowserAsk, ConversationBrowserTool, ConversationPermission,
    ConversationPermissionAsk, ConversationPermissionOptionEffect, ConversationPermissionOrigin,
    ConversationPublishAsk, ConversationReviewEntry, ConversationReviewKind,
};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::oneshot;
use uuid::Uuid;

pub const APP_REVIEW_DEADLINE: Duration = Duration::from_millis(MCP_APP_REVIEW_DEADLINE_MS);
pub const ALLOW: &str = "allow";
pub const DENY: &str = "deny";
pub const ALLOW_APP: &str = "nessa.remember.allow";
fn options(
    ask: ReviewAsk,
) -> &'static [(
    &'static str,
    &'static str,
    ConversationPermissionOptionEffect,
)] {
    const TOOL: [(&str, &str, ConversationPermissionOptionEffect); 2] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const MESSAGE: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow this app",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const BROWSER_READ: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow reading this site",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    const BROWSER_EFFECT: [(&str, &str, ConversationPermissionOptionEffect); 3] = [
        (ALLOW, "Allow", ConversationPermissionOptionEffect::Allow),
        (
            ALLOW_APP,
            "Always allow this on this site",
            ConversationPermissionOptionEffect::Allow,
        ),
        (DENY, "Deny", ConversationPermissionOptionEffect::Deny),
    ];
    match ask {
        ReviewAsk::RunTool
        | ReviewAsk::WriteFolder
        | ReviewAsk::BrowserTabs
        | ReviewAsk::PublishPage => &TOOL,
        ReviewAsk::SendMessage => &MESSAGE,
        ReviewAsk::BrowserRead => &BROWSER_READ,
        ReviewAsk::BrowserEffect => &BROWSER_EFFECT,
    }
}
pub const MAX_OPEN_APP_REVIEWS: usize = 16;
const _: () = assert!(MAX_OPEN_REVIEWS + MAX_OPEN_APP_REVIEWS == MAX_LISTED_REVIEWS);
pub const MAX_APP_REVIEW_BYTES: usize = 16_000;
pub const MAX_RELEASED_MOUNTS: usize = 1024;
pub const MAX_HELD_CONTEXTS: usize = UserMessage::MAX_APP_MODEL_CONTEXTS;
const APP_REVIEW_PREFIX: &str = "app-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewAsk {
    RunTool,
    SendMessage,
    WriteFolder,
    BrowserEffect,
    BrowserRead,
    BrowserTabs,
    PublishPage,
}

impl ReviewAsk {
    fn shown(self) -> ConversationPermissionAsk {
        match self {
            Self::RunTool
            | Self::WriteFolder
            | Self::BrowserEffect
            | Self::BrowserRead
            | Self::BrowserTabs
            | Self::PublishPage => ConversationPermissionAsk::Tool,
            Self::SendMessage => ConversationPermissionAsk::Message,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewAnswerer {
    pub principal_id: nessa_auth_ports::domain::PrincipalId,
    pub surface_id: String,
    pub request_id: String,
    pub owner: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewEnd {
    Allowed(ReviewAnswerer),
    AllowedForApp(ReviewAnswerer),
    Denied(ReviewAnswerer),
    Expired,
    Withdrawn {
        cause: McpAppWithdrawal,
        by: Option<McpAppInitiator>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewAnswer {
    NotAnAppReview,
    Stale,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewRefusal {
    Full,
    TooLarge,
    Released,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextRefusal {
    Full,
    Gone(ReviewRefusal),
}

struct Pending {
    review: ConversationPermission,
    bytes: usize,
    app: McpAppRef,
    end: oneshot::Sender<ReviewEnd>,
}

pub struct AppReviews {
    state: Mutex<Reviews>,
    updates: tokio::sync::Mutex<()>,
    dropped: Arc<dyn DroppedContexts>,
    changed: LiveChangePublisher,
}
#[derive(Default)]
struct Reviews {
    epoch: u64,
    pending: BTreeMap<u64, Pending>,
    next: u64,
    bytes: usize,
    released: VecDeque<McpAppRef>,
    ended: bool,
    deleted: bool,
    contexts: Vec<HeldContext>,
    messages: HashSet<String>,
}
struct HeldContext {
    app: McpAppRef,
    context: AppModelContext,
    update: McpAppAuditRecord,
}
fn updates(contexts: Vec<HeldContext>) -> Vec<McpAppAuditRecord> {
    contexts.into_iter().map(|held| held.update).collect()
}
fn drop_record(
    update: McpAppAuditRecord,
    cause: ContextDrop,
    by: &McpAppInitiator,
) -> McpAppAuditRecord {
    McpAppAuditRecord {
        phase: McpAppAuditPhase::ContextDropped { cause },
        initiator: by.clone(),
        ..update
    }
}
impl Reviews {
    fn key(&self, permission: &str) -> Option<u64> {
        self.pending
            .iter()
            .find(|(_, open)| open.review.permission_id == permission)
            .map(|(key, _)| *key)
    }
    fn remove(&mut self, key: u64) -> Option<Pending> {
        let open = self.pending.remove(&key)?;
        self.bytes -= open.bytes;
        Some(open)
    }
    fn live(&self, epoch: u64, app: &McpAppRef) -> Result<(), ReviewRefusal> {
        if self.ended || epoch != self.epoch {
            Err(ReviewRefusal::Ended)
        } else if self.released.contains(app) {
            Err(ReviewRefusal::Released)
        } else {
            Ok(())
        }
    }
}

pub struct Waiting {
    reviews: Arc<AppReviews>,
    pub permission_id: String,
    ended: Option<oneshot::Receiver<ReviewEnd>>,
}

impl AppReviews {
    pub fn new(dropped: Arc<dyn DroppedContexts>, changed: LiveChangePublisher) -> Self {
        Self {
            state: Mutex::default(),
            updates: tokio::sync::Mutex::default(),
            dropped,
            changed,
        }
    }

    fn report_dropped(
        &self,
        updates: Vec<McpAppAuditRecord>,
        cause: ContextDrop,
        by: &McpAppInitiator,
    ) {
        report_dropped(self.dropped.as_ref(), updates, cause, by);
    }

    pub fn begin(&self) -> u64 {
        let (epoch, dropped) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.epoch += 1;
            state.ended = state.deleted;
            state.bytes = 0;
            state.pending.clear();
            (state.epoch, updates(std::mem::take(&mut state.contexts)))
        };
        (self.changed)();
        self.report_dropped(
            dropped,
            ContextDrop::ConversationEnded,
            &McpAppInitiator::System,
        );
        epoch
    }

    pub fn delete(&self, by: &McpAppInitiator, release: impl FnOnce()) {
        let (ended, dropped) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.deleted = true;
            if !state.ended {
                release();
            }
            state.ended = true;
            state.released.clear();
            state.bytes = 0;
            (
                std::mem::take(&mut state.pending),
                updates(std::mem::take(&mut state.contexts)),
            )
        };
        (self.changed)();
        self.report_dropped(dropped, ContextDrop::ConversationEnded, by);
        withdraw_ended(ended, by);
    }

    pub async fn one_update(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.updates.lock().await
    }

    pub fn room(&self, epoch: u64, app: &McpAppRef, holds: bool) -> Result<(), ContextRefusal> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.live(epoch, app).map_err(ContextRefusal::Gone)?;
        let others = state
            .contexts
            .iter()
            .filter(|held| &held.app != app)
            .count();
        if holds && others >= MAX_HELD_CONTEXTS {
            return Err(ContextRefusal::Full);
        }
        Ok(())
    }

    pub fn hold(
        &self,
        epoch: u64,
        app: &McpAppRef,
        context: Option<AppModelContext>,
        update: &McpAppAuditRecord,
    ) -> Result<(), NotHeld> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.live(epoch, app).is_err() {
            return match context {
                Some(_) => Err(NotHeld),
                None => Ok(()),
            };
        }
        state.contexts.retain(|held| &held.app != app);
        if let Some(context) = context {
            state.contexts.push(HeldContext {
                app: app.clone(),
                context,
                update: update.clone(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn start_message(self: &Arc<Self>, execution: &str) -> Option<MessageInFlight> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state
            .messages
            .insert(execution.to_owned())
            .then(|| MessageInFlight {
                reviews: self.clone(),
                execution: execution.to_owned(),
            })
    }

    #[cfg(test)]
    pub fn held(&self) -> Vec<AppModelContext> {
        self.state
            .lock()
            .expect("app reviews")
            .contexts
            .iter()
            .map(|held| held.context.clone())
            .collect()
    }

    #[must_use]
    pub fn take_held(&self) -> Taken {
        let taken = std::mem::take(
            &mut self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contexts,
        );
        let (contexts, updates) = taken
            .into_iter()
            .map(|held| (held.context, held.update))
            .unzip();
        Taken {
            contexts,
            updates,
            dropped: self.dropped.clone(),
            armed: true,
        }
    }

    pub fn admit(&self, epoch: u64, app: &McpAppRef) -> Result<(), ReviewRefusal> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .live(epoch, app)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open(
        self: &Arc<Self>,
        epoch: u64,
        permission_id: String,
        ask: ReviewAsk,
        app: &McpAppRef,
        server: &str,
        tool: &str,
        arguments_json: &str,
    ) -> Result<Waiting, ReviewRefusal> {
        let review = review_of(
            &format!("{:032x}", Uuid::new_v4().as_u128()),
            &permission_id,
            ask,
            app,
            server,
            tool,
            arguments_json,
        );
        self.admit_review(epoch, permission_id, app, review)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_browser(
        self: &Arc<Self>,
        epoch: u64,
        permission_id: String,
        ask: ReviewAsk,
        app: &McpAppRef,
        server: &str,
        arguments_json: &str,
        browser: ConversationBrowserAsk,
    ) -> Result<Waiting, ReviewRefusal> {
        let review = browser_review(
            review_of(
                &format!("{:032x}", Uuid::new_v4().as_u128()),
                &permission_id,
                ask,
                app,
                server,
                browser_tool_name(browser.tool),
                arguments_json,
            ),
            ask,
            browser,
        );
        self.admit_review(epoch, permission_id, app, review)
    }

    pub fn open_publish(
        self: &Arc<Self>,
        epoch: u64,
        permission_id: String,
        app: &McpAppRef,
        server: &str,
        publish: ConversationPublishAsk,
    ) -> Result<Waiting, ReviewRefusal> {
        let arguments = serde_json::to_string(&publish).map_err(|_| ReviewRefusal::TooLarge)?;
        let review = ConversationPermission {
            publish: Some(publish),
            ..review_of(
                &format!("{:032x}", Uuid::new_v4().as_u128()),
                &permission_id,
                ReviewAsk::PublishPage,
                app,
                server,
                super::PUBLISH_PAGE_TOOL,
                &arguments,
            )
        };
        self.admit_review(epoch, permission_id, app, review)
    }

    fn admit_review(
        self: &Arc<Self>,
        epoch: u64,
        permission_id: String,
        app: &McpAppRef,
        review: ConversationPermission,
    ) -> Result<Waiting, ReviewRefusal> {
        let (end, ended) = oneshot::channel();
        let bytes = encoded_len(&review);
        if bytes > MAX_APP_REVIEW_BYTES {
            return Err(ReviewRefusal::TooLarge);
        }
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.live(epoch, app)?;
        if state.pending.len() >= MAX_OPEN_APP_REVIEWS || state.bytes + bytes > MAX_APP_REVIEW_BYTES
        {
            return Err(ReviewRefusal::Full);
        }
        state.next += 1;
        let key = state.next;
        state.bytes += bytes;
        state.pending.insert(
            key,
            Pending {
                review,
                bytes,
                app: app.clone(),
                end,
            },
        );
        drop(state);
        (self.changed)();
        Ok(Waiting {
            reviews: self.clone(),
            permission_id,
            ended: Some(ended),
        })
    }

    pub fn issue<T>(
        &self,
        epoch: u64,
        app: &McpAppRef,
        issue: impl FnOnce() -> T,
    ) -> Result<T, ReviewRefusal> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.live(epoch, app)?;
        Ok(issue())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn reviews(&self) -> Vec<ConversationPermission> {
        self.state
            .lock()
            .expect("app reviews")
            .pending
            .values()
            .map(|pending| pending.review.clone())
            .collect()
    }

    pub fn entries(&self) -> Vec<ConversationReviewEntry> {
        self.state
            .lock()
            .expect("app reviews")
            .pending
            .values()
            .map(|pending| {
                review_entry(
                    &pending.review.review,
                    ConversationReviewKind::App,
                    &pending.review.tool_name,
                )
            })
            .collect()
    }

    pub fn awaited(&self) -> Vec<AwaitedReview> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let reviews = state.pending.values().map(|pending| &pending.review);
        reviews
            .map(|review| AwaitedReview {
                execution: review.execution_id.clone(),
                permission: review.permission_id.clone(),
            })
            .collect()
    }

    pub fn review(&self, key: &str) -> Option<ConversationPermission> {
        self.state
            .lock()
            .expect("app reviews")
            .pending
            .values()
            .find(|pending| pending.review.review == key)
            .map(|pending| pending.review.clone())
    }

    pub fn answer(
        &self,
        execution: &str,
        permission: &str,
        review: &str,
        option: &str,
        by: ReviewAnswerer,
    ) -> ReviewAnswer {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(key) = state.key(permission) else {
            return ReviewAnswer::NotAnAppReview;
        };
        let open = &state.pending[&key].review;
        if open.execution_id != execution || open.review != review {
            return ReviewAnswer::Stale;
        }
        let end = match open.options.iter().find(|offered| offered.id == option) {
            Some(offered) if offered.id == ALLOW_APP => ReviewEnd::AllowedForApp(by),
            Some(offered) => match offered.effect {
                ConversationPermissionOptionEffect::Allow => ReviewEnd::Allowed(by),
                ConversationPermissionOptionEffect::Deny => ReviewEnd::Denied(by),
            },
            None => return ReviewAnswer::Stale,
        };
        let open = state.remove(key).expect("present");
        drop(state);
        (self.changed)();
        let _ = open.end.send(end);
        ReviewAnswer::Ended
    }

    pub fn cancel(
        &self,
        execution: &str,
        permission: &str,
        review: &str,
        by: ReviewAnswerer,
    ) -> ReviewAnswer {
        self.answer(execution, permission, review, DENY, by)
    }

    pub fn withdraw(&self, permission: &str) {
        self.end_one(
            permission,
            ReviewEnd::Withdrawn {
                cause: McpAppWithdrawal::RequestCancelled,
                by: None,
            },
        );
    }

    fn end_one(&self, permission: &str, end: ReviewEnd) {
        let open = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.key(permission).and_then(|key| state.remove(key))
        };
        if let Some(open) = open {
            (self.changed)();
            let _ = open.end.send(end);
        }
    }

    pub fn release_app(&self, app: &McpAppRef, by: &McpAppInitiator, release: impl FnOnce()) {
        let (ended, dropped): (Vec<Pending>, _) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !state.released.contains(app) {
                if state.released.len() == MAX_RELEASED_MOUNTS {
                    state.released.pop_front();
                }
                state.released.push_back(app.clone());
            }
            let keys: Vec<u64> = state
                .pending
                .iter()
                .filter(|(_, open)| &open.app == app)
                .map(|(key, _)| *key)
                .collect();
            let (dropped, kept) = std::mem::take(&mut state.contexts)
                .into_iter()
                .partition(|held| &held.app == app);
            state.contexts = kept;
            release();
            (
                keys.into_iter()
                    .filter_map(|key| state.remove(key))
                    .collect(),
                updates(dropped),
            )
        };
        if !ended.is_empty() {
            (self.changed)();
        }
        self.report_dropped(dropped, ContextDrop::Released, by);
        for open in ended {
            let _ = open.end.send(ReviewEnd::Withdrawn {
                cause: McpAppWithdrawal::AppTornDown,
                by: Some(by.clone()),
            });
        }
    }

    pub fn end(&self, epoch: u64, by: &McpAppInitiator, release: impl FnOnce()) {
        let (ended, dropped) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.ended || epoch != state.epoch {
                return;
            }
            state.ended = true;
            release();
            state.bytes = 0;
            (
                std::mem::take(&mut state.pending),
                updates(std::mem::take(&mut state.contexts)),
            )
        };
        (self.changed)();
        self.report_dropped(dropped, ContextDrop::ConversationEnded, by);
        withdraw_ended(ended, by);
    }
}

pub struct Taken {
    contexts: Vec<AppModelContext>,
    updates: Vec<McpAppAuditRecord>,
    dropped: Arc<dyn DroppedContexts>,
    armed: bool,
}
impl Taken {
    pub fn contexts(&self) -> Vec<AppModelContext> {
        self.contexts.clone()
    }

    pub fn asking(&mut self) {
        self.armed = false;
    }

    pub fn handed_back(&mut self) {
        self.armed = true;
    }
}
impl Drop for Taken {
    fn drop(&mut self) {
        if self.armed {
            report_dropped(
                self.dropped.as_ref(),
                std::mem::take(&mut self.updates),
                ContextDrop::NotSent,
                &McpAppInitiator::System,
            );
        }
    }
}

fn report_dropped(
    dropped: &dyn DroppedContexts,
    updates: Vec<McpAppAuditRecord>,
    cause: ContextDrop,
    by: &McpAppInitiator,
) {
    for update in updates {
        dropped.context_dropped(drop_record(update, cause, by));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotHeld;

pub struct MessageInFlight {
    reviews: Arc<AppReviews>,
    execution: String,
}
impl Drop for MessageInFlight {
    fn drop(&mut self) {
        let mut state = self
            .reviews
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.messages.remove(&self.execution);
    }
}

pub fn fits(
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    tool: &str,
    arguments_json: &str,
) -> bool {
    encoded_len(&review_of(
        &"0".repeat(32),
        permission_id,
        ask,
        app,
        server,
        tool,
        arguments_json,
    )) <= MAX_APP_REVIEW_BYTES
}

pub fn fits_browser(
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    arguments_json: &str,
    browser: &ConversationBrowserAsk,
) -> bool {
    encoded_len(&browser_review(
        review_of(
            &"0".repeat(32),
            permission_id,
            ask,
            app,
            server,
            browser_tool_name(browser.tool),
            arguments_json,
        ),
        ask,
        browser.clone(),
    )) <= MAX_APP_REVIEW_BYTES
}

pub const fn domain_browser_tool(tool: ConversationBrowserTool) -> BrowserTool {
    match tool {
        ConversationBrowserTool::BrowserTabs => BrowserTool::Tabs,
        ConversationBrowserTool::BrowserRead => BrowserTool::Read,
        ConversationBrowserTool::BrowserScreenshot => BrowserTool::Screenshot,
        ConversationBrowserTool::BrowserNavigate => BrowserTool::Navigate,
        ConversationBrowserTool::BrowserAct => BrowserTool::Act,
    }
}

pub const fn conversation_browser_tool(tool: BrowserTool) -> ConversationBrowserTool {
    match tool {
        BrowserTool::Tabs => ConversationBrowserTool::BrowserTabs,
        BrowserTool::Read => ConversationBrowserTool::BrowserRead,
        BrowserTool::Screenshot => ConversationBrowserTool::BrowserScreenshot,
        BrowserTool::Navigate => ConversationBrowserTool::BrowserNavigate,
        BrowserTool::Act => ConversationBrowserTool::BrowserAct,
    }
}

pub const fn browser_tool_name(tool: ConversationBrowserTool) -> &'static str {
    domain_browser_tool(tool).name()
}

fn browser_options(
    ask: ReviewAsk,
    browser: &ConversationBrowserAsk,
) -> Vec<(&'static str, String, ConversationPermissionOptionEffect)> {
    let tool = domain_browser_tool(browser.tool);
    let saved = tool.rule_tool();
    let does = if saved == BrowserTool::Read.name() {
        "reading"
    } else if saved == BrowserTool::Navigate.name() {
        "opening"
    } else {
        "on"
    };
    let always = browser
        .site
        .as_ref()
        .filter(|_| tool != BrowserTool::Tabs)
        .map(|site| format!("Always allow {does} {site}"))
        .filter(|_| options(ask).iter().any(|&(id, _, _)| id == ALLOW_APP));
    let mut offered = vec![(
        ALLOW,
        "Allow once".to_owned(),
        ConversationPermissionOptionEffect::Allow,
    )];
    if let Some(label) = always {
        offered.push((ALLOW_APP, label, ConversationPermissionOptionEffect::Allow));
    }
    offered.push((
        DENY,
        "Deny".to_owned(),
        ConversationPermissionOptionEffect::Deny,
    ));
    offered
}

fn review_of(
    key: &str,
    permission_id: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    server: &str,
    tool: &str,
    arguments_json: &str,
) -> ConversationPermission {
    ConversationPermission {
        review: key.to_owned(),
        execution_id: app.execution_id.clone(),
        permission_id: permission_id.to_owned(),
        tool_id: app.tool_id.clone(),
        title: match ask {
            ReviewAsk::RunTool => format!("An app asks to run {tool} on {server}"),
            ReviewAsk::SendMessage => {
                format!("The {tool} app on {server} asks to send a message as you")
            }
            ReviewAsk::WriteFolder => {
                "A remote agent asks to write in the folder you shared".to_owned()
            }
            ReviewAsk::BrowserEffect => "An agent asks to use the browser".to_owned(),
            ReviewAsk::BrowserRead => "An agent asks to read a browser tab".to_owned(),
            ReviewAsk::BrowserTabs => "An agent asks to see your browser tabs".to_owned(),
            ReviewAsk::PublishPage => "An agent asks to publish a page".to_owned(),
        },
        tool_name: tool.to_owned(),
        arguments_json: arguments_json.to_owned(),
        options: options(ask)
            .iter()
            .map(|&(id, label, effect)| permission_option(id, label, effect, false))
            .collect(),
        origin: ConversationPermissionOrigin::App {
            server: server.to_owned(),
            tool: tool.to_owned(),
        },
        ask: ask.shown(),
        deadline: None,
        browser: None,
        publish: None,
        push: None,
    }
}

fn browser_review(
    review: ConversationPermission,
    ask: ReviewAsk,
    browser: ConversationBrowserAsk,
) -> ConversationPermission {
    ConversationPermission {
        options: browser_options(ask, &browser)
            .iter()
            .map(|(id, label, effect)| permission_option(id, label, *effect, false))
            .collect(),
        browser: Some(browser),
        ..review
    }
}

fn encoded_len(review: &ConversationPermission) -> usize {
    serde_json::to_vec(review).map_or(usize::MAX, |encoded| encoded.len())
}

fn withdraw_ended(ended: BTreeMap<u64, Pending>, by: &McpAppInitiator) {
    for (_, open) in ended {
        let _ = open.end.send(ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::ConversationEnded,
            by: Some(by.clone()),
        });
    }
}

pub fn new_review_id() -> String {
    format!("{APP_REVIEW_PREFIX}{}", Uuid::new_v4())
}

impl Waiting {
    pub async fn ended(mut self, deadline: Duration) -> ReviewEnd {
        let ended = self.ended.as_mut().expect("waited once");
        let end = match nessa_timer::clock::timeout(deadline, &mut *ended).await {
            Ok(end) => end,
            Err(_) => {
                self.reviews
                    .end_one(&self.permission_id, ReviewEnd::Expired);
                ended.await
            }
        };
        self.ended = None;
        end.unwrap_or(ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::ConversationEnded,
            by: Some(McpAppInitiator::System),
        })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if self.ended.is_some() {
            self.reviews.withdraw(&self.permission_id);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/app_reviews.rs"]
mod tests;
