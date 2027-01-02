use nessa_app_package::{
    lent_call_params, InputRefused, LentTool, LentToolDecision, LentToolFacts,
    LentToolPolicyEvaluator, MAX_TOOL_INPUTS,
};
use nessa_auth::application::session::{AgentAsk, ScopedAppSession, SessionKind};
use nessa_auth::domain::PrincipalId;
use nessa_installed_apps::application::InstalledApps;
use nessa_mcp_servers::application::lent_tool_named;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, Semaphore};

use super::app_session::MOST_CALLS_WAITING;
use super::app_session::{self, session_of_app};
use super::method_list::ProductMethod;
use super::session_journal::{AgentsUse, MayGoOn, SocketJournal};
use super::socket::FULL;
use super::state::{note_limit, ProductRouteState};
use crate::conversation::application::{
    CompanionOwner, KeptCompanion, LendsEverywhere, SetterSignIn,
};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{CompanionLends, CompanionUseNumber};

mod as_person;
mod names;
mod nessas;

pub use names::LentNames;

const CLIENT: &str = "lent-tool";
const NESSA: &str = "nessa";
const MOST_EXACT: u64 = (1 << 53) - 1;
const NOT_LENT: &str = "not_lent";
const UNAVAILABLE: &str = "unavailable";

#[derive(Clone)]
pub struct LentTools {
    state: ProductRouteState,
    policy: Arc<dyn LentToolPolicyEvaluator>,
    lines: Arc<Mutex<Lines>>,
}

type Lines = HashMap<(String, PrincipalId), Arc<Line>>;

struct Line {
    room: Semaphore,
    turn: tokio::sync::Mutex<()>,
}

#[derive(Clone, Debug)]
pub struct Lent {
    pub name: String,
    pub tool: LentTool,
    by: Lender,
}

#[derive(Clone, Debug)]
enum Lender {
    Beside(KeptCompanion),
    Everywhere(LendsEverywhere),
}

impl Lender {
    fn principal(&self) -> &PrincipalId {
        match self {
            Self::Beside(beside) => &beside.set_by,
            Self::Everywhere(lender) => &lender.principal,
        }
    }

    fn place(&self) -> Option<&str> {
        match self {
            Self::Beside(beside) => beside.companion.words.at.as_deref(),
            Self::Everywhere(_) => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Numbers {
    Sent(Vec<CompanionUseNumber>),
    Answered(Vec<CompanionUseNumber>),
}

enum As {
    App(Box<ScopedAppSession>),
    Person(SetterSignIn),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UseRefused {
    NotLent,
    Input(InputRefused),
    Unavailable,
    Call { code: String, message: String },
}

impl LentTools {
    pub fn new(state: ProductRouteState, policy: Arc<dyn LentToolPolicyEvaluator>) -> Self {
        Self {
            state,
            policy,
            lines: Arc::default(),
        }
    }

    pub async fn lent_to(&self, chat: &ConversationId) -> Result<Vec<Lent>, UseRefused> {
        let (Some(service), Some(apps)) = (
            self.state.conversation.service.as_ref(),
            self.state.accounts.apps.as_ref(),
        ) else {
            return Ok(Vec::new());
        };
        let standing = service
            .standing_companions(chat)
            .await
            .map_err(|_| UseRefused::Unavailable)?;
        let everywhere = service.lend_everywhere(chat).await;
        let everywhere = everywhere.map_err(|_| UseRefused::Unavailable)?;
        let policy = self.policy.as_ref();
        let mut lent = lent_beside(apps, policy, standing).await?;
        lent.extend(lent_everywhere(apps, policy, everywhere).await?);
        Ok(lent)
    }

    pub async fn use_tool(
        &self,
        chat: &ConversationId,
        name: &str,
        added: Map<String, Value>,
        stop: watch::Receiver<bool>,
    ) -> Result<Value, UseRefused> {
        let asked = self.one(chat, name).await?;
        let line = self.line(chat, asked.by.principal());
        let stopped = stop.clone();
        in_turn(&line, stop, async {
            let now = self.one(chat, &asked.name).await?;
            let session = self.session(&now).await?;
            if now.by.principal() != asked.by.principal() {
                return Err(UseRefused::NotLent);
            }
            let service = self.state.conversation.service.clone();
            let (of, read) = (chat.clone(), now.by.clone());
            let may_go_on = move || -> MayGoOn {
                let (service, of) = (service.clone(), of.clone());
                let (read, stopped) = (read.clone(), stopped.clone());
                Box::pin(async move {
                    let service = service.ok_or(NOT_LENT)?;
                    let steady = match &read {
                        Lender::Beside(beside) => service.companion_lends_steady(&of, beside).await,
                        Lender::Everywhere(lender) => {
                            service.lends_everywhere_steady(&of, lender).await
                        }
                    };
                    let steady = steady.map_err(|_| UNAVAILABLE)?.ok_or(NOT_LENT)?;
                    if *stopped.borrow() {
                        return Err(UNAVAILABLE);
                    }
                    Ok(Some(steady))
                })
            };
            let tells = self.tells_the_view(chat, &now);
            self.call(chat, now, session, added, may_go_on, tells).await
        })
        .await
    }

    async fn one(&self, chat: &ConversationId, name: &str) -> Result<Lent, UseRefused> {
        let mut lent = self.lent_to(chat).await?;
        let found = lent_tool_named(name, lent.iter().map(|one| one.name.as_str()));
        found
            .map(|found| lent.swap_remove(found))
            .ok_or(UseRefused::NotLent)
    }

    fn line(&self, chat: &ConversationId, app: &PrincipalId) -> Arc<Line> {
        let mut lines = self.lines.lock().expect("lines of lent tools");
        lines.retain(|_, line| Arc::strong_count(line) > 1);
        let line = lines.entry((chat.to_string(), app.clone()));
        line.or_insert_with(|| Arc::new(Line::new())).clone()
    }

    async fn session(&self, lent: &Lent) -> Result<As, UseRefused> {
        let organization = match &lent.by {
            Lender::Beside(beside) if beside.companion.key.owner == CompanionOwner::Nessa => {
                return Ok(As::Person(beside.signed_in.clone()));
            }
            Lender::Beside(beside) => &beside.organization,
            Lender::Everywhere(lender) => &lender.organization,
        };
        let session = session_of_app(&self.state, organization, lent.by.principal())
            .await
            .map(|session| As::App(Box::new(session)));
        session.map_err(|error| {
            if error.is_momentary() {
                UseRefused::Unavailable
            } else {
                refused("not_allowed")
            }
        })
    }

    fn tells_the_view(
        &self,
        chat: &ConversationId,
        lent: &Lent,
    ) -> impl Fn(Numbers) + Send + Sync + 'static {
        let service = self.state.conversation.service.clone();
        let (chat, lent) = (chat.clone(), lent.clone());
        let this_use = Mutex::new(None);
        move |numbers| {
            let (Some(service), Lender::Beside(beside)) = (&service, &lent.by) else {
                return;
            };
            let mut this_use = this_use.lock().expect("the number of this use");
            match numbers {
                Numbers::Sent(sent) => {
                    *this_use = service.companion_used(&chat, beside, lent.tool.name(), sent);
                }
                Numbers::Answered(answered) => {
                    if let Some(number) = *this_use {
                        service.companion_answered(&chat, number, answered);
                    }
                }
            }
        }
    }

    async fn call(
        &self,
        chat: &ConversationId,
        lent: Lent,
        session: As,
        added: Map<String, Value>,
        may_go_on: impl Fn() -> MayGoOn + Send + Sync + 'static,
        tells: impl Fn(Numbers) + Send + Sync + 'static,
    ) -> Result<Value, UseRefused> {
        let tells = Arc::new(tells);
        let goes_ahead = tells.clone();
        let sent = numbers_in(&added);
        let room = MAX_TOOL_INPUTS.saturating_sub(sent.len());
        let place = lent.by.place();
        let mut params = lent_call_params(&lent.tool, place, added).map_err(UseRefused::Input)?;
        let takes_an_id =
            ProductMethod::parse(lent.tool.method()).is_some_and(ProductMethod::takes_a_request_id);
        if takes_an_id {
            params
                .entry("requestId")
                .or_insert_with(|| Value::String(uuid::Uuid::new_v4().to_string()));
        }
        let asked_by = AgentsUse {
            ask: AgentAsk {
                chat: chat.to_string(),
                tool: lent.name,
            },
            may_go_on: Box::new(may_go_on),
            goes_ahead: Box::new(move || goes_ahead(Numbers::Sent(sent.clone()))),
        };
        let frame = RequestFrame {
            kind: "req".to_owned(),
            id: uuid::Uuid::new_v4().to_string(),
            method: lent.tool.method().to_owned(),
            params: Value::Object(params),
        };
        let state = &self.state;
        let answer = answered(match session {
            As::App(session) => {
                let identity = session.app_identity().clone();
                let journal = SocketJournal::lent(state, SessionKind::App, identity, asked_by);
                app_session::call_once(state, *session, journal, CLIENT, frame)
                    .await
                    .map_err(refused)?
            }
            As::Person(signed_in) => {
                let identity = signed_in.0.session().clone();
                let journal = SocketJournal::lent(state, SessionKind::Person, identity, asked_by);
                as_person::call(state, signed_in, journal, CLIENT, frame).await
            }
        })?;
        let mut numbers = answer.as_object().map(numbers_in).unwrap_or_default();
        numbers.truncate(room);
        if !numbers.is_empty() {
            tells(Numbers::Answered(numbers));
        }
        Ok(answer)
    }
}

fn numbers_in(told: &Map<String, Value>) -> Vec<CompanionUseNumber> {
    told.iter()
        .filter_map(|(name, value)| {
            Some(CompanionUseNumber {
                name: name.clone(),
                value: value.as_i64().filter(|n| n.unsigned_abs() <= MOST_EXACT)?,
            })
        })
        .collect()
}

impl Line {
    fn new() -> Self {
        Self {
            room: Semaphore::new(MOST_CALLS_WAITING + 1),
            turn: tokio::sync::Mutex::new(()),
        }
    }
}

async fn in_turn<T>(
    line: &Line,
    mut stop: watch::Receiver<bool>,
    call: impl Future<Output = Result<T, UseRefused>>,
) -> Result<T, UseRefused> {
    let Ok(_room) = line.room.try_acquire() else {
        note_limit("socket.program_calls");
        return Err(refused(FULL));
    };
    let _turn = tokio::select! {
        biased;
        Ok(_) = stop.wait_for(|stopped| *stopped) => return Err(UseRefused::Unavailable),
        turn = line.turn.lock() => turn,
    };
    call.await
}

pub async fn lent_beside(
    apps: &InstalledApps,
    policy: &dyn LentToolPolicyEvaluator,
    standing: Vec<KeptCompanion>,
) -> Result<Vec<Lent>, UseRefused> {
    let views: Vec<_> = standing
        .iter()
        .filter_map(|one| match &one.companion.key.owner {
            CompanionOwner::App(app) => Some((app.clone(), one.companion.key.view.clone())),
            CompanionOwner::Nessa => None,
        })
        .collect();
    let of_apps = if views.is_empty() {
        Vec::new()
    } else {
        apps.lent_by(&views)
            .await
            .map_err(|_| UseRefused::Unavailable)?
    };
    let mut of_apps = of_apps.into_iter();
    Ok(standing
        .iter()
        .flat_map(|beside| {
            let key = &beside.companion.key;
            let (owner, tools) = match &key.owner {
                CompanionOwner::App(app) => (app.as_str(), of_apps.next().unwrap_or_default()),
                CompanionOwner::Nessa => (NESSA, nessas::lent_by(&key.view).to_vec()),
            };
            let by = Lender::Beside(beside.clone());
            lent(policy, owner, &by, beside.companion.words.lends, tools)
        })
        .collect())
}

pub async fn lent_everywhere(
    apps: &InstalledApps,
    policy: &dyn LentToolPolicyEvaluator,
    everywhere: Vec<LendsEverywhere>,
) -> Result<Vec<Lent>, UseRefused> {
    if everywhere.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<_> = everywhere.iter().map(|one| one.app.clone()).collect();
    let tools = apps.lent_everywhere_by(&ids).await;
    let tools = tools.map_err(|_| UseRefused::Unavailable)?;
    let each = everywhere.into_iter().zip(tools);
    Ok(each
        .flat_map(|(lender, tools)| {
            let app = lender.app.clone();
            let by = Lender::Everywhere(lender);
            lent(policy, app.as_str(), &by, CompanionLends::Everything, tools)
        })
        .collect())
}

fn lent(
    policy: &dyn LentToolPolicyEvaluator,
    owner: &str,
    by: &Lender,
    lends: CompanionLends,
    tools: Vec<LentTool>,
) -> Vec<Lent> {
    tools
        .into_iter()
        .filter(|tool| !tool.needs_place() || by.place().is_some())
        .filter(|tool| {
            let right = ProductMethod::parse(tool.method()).and_then(ProductMethod::right);
            let facts = LentToolFacts {
                name: tool.name(),
                access: right.map(|right| right.access),
                view_lends: lends,
            };
            policy.decide(&facts) == LentToolDecision::Allow
        })
        .map(|tool| Lent {
            name: format!("{owner}/{}", tool.name()),
            tool,
            by: by.clone(),
        })
        .collect()
}

fn refused(code: &str) -> UseRefused {
    UseRefused::Call {
        code: code.to_owned(),
        message: String::new(),
    }
}

fn answered(answer: OutgoingMessage) -> Result<Value, UseRefused> {
    let OutgoingMessage::Response(frame) = answer else {
        return Err(UseRefused::Unavailable);
    };
    match frame.error {
        Some(error) if error.code == NOT_LENT => Err(UseRefused::NotLent),
        Some(error) if error.code == UNAVAILABLE => Err(UseRefused::Unavailable),
        Some(error) => Err(UseRefused::Call {
            message: match &error.details {
                Some(details) => match details.get("reason").and_then(Value::as_str) {
                    Some(reason) => reason.to_owned(),
                    None => details.to_string(),
                },
                None => error.message,
            },
            code: error.code,
        }),
        None => Ok(frame.payload.unwrap_or(Value::Null)),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::conversation::application::{Companion, CompanionKey, CompanionWords};
    use futures_util::FutureExt;
    use nessa_app_package::CedarLentToolPolicy;
    use nessa_auth::application::ports::{AccessError, PortFuture};
    use nessa_auth::application::session::{AuthenticatedSession, SignedIn};
    use nessa_auth::domain::OrganizationId;
    use nessa_types::app_identity::ExtensionAppId;

    pub(in crate::product) struct Held {
        pub session: AuthenticatedSession,
        pub may_still: Result<bool, AccessError>,
    }

    impl Held {
        fn by(person: &str) -> Self {
            Self {
                session: nessa_gateway_frame::testing::person(person, "organization"),
                may_still: Ok(true),
            }
        }

        pub(in crate::product) fn through(session: &AuthenticatedSession) -> Self {
            Self {
                session: session.clone(),
                may_still: Ok(true),
            }
        }
    }

    impl SignedIn for Held {
        fn session(&self) -> &AuthenticatedSession {
            &self.session
        }

        fn may_still_call(&self, _: &'static str) -> PortFuture<'_, bool> {
            Box::pin(async move { self.may_still })
        }
    }

    fn policy() -> Arc<dyn LentToolPolicyEvaluator> {
        Arc::new(CedarLentToolPolicy::new().expect("the shipped policies load"))
    }

    pub(in crate::product) const CHAT: &str = "6f0c1c8e-7c0b-4c58-9b3a-1f0e6f1b2c3d";

    pub(in crate::product) fn phone(at: Option<&str>, set_by: &PrincipalId) -> KeptCompanion {
        KeptCompanion {
            companion: Companion {
                key: CompanionKey {
                    owner: CompanionOwner::App(ExtensionAppId::new("notes").unwrap()),
                    view: "phone".to_owned(),
                },
                words: CompanionWords {
                    at: at.map(str::to_owned),
                    title: "iPhone".to_owned(),
                    status: None,
                    lends: CompanionLends::Everything,
                },
            },
            set_by: set_by.clone(),
            signed_in: SetterSignIn(Arc::new(Held::by(set_by.as_str()))),
            set_for: PrincipalId::new("owner").unwrap(),
            organization: OrganizationId::new("organization").unwrap(),
            last_use: None,
        }
    }

    pub(in crate::product) const PHONE: &str = "4F2E1B6A-0000-4000-8000-000000000001";

    pub(in crate::product) fn nessas_phone(
        signed_in: impl SignedIn + 'static,
        lends: CompanionLends,
    ) -> KeptCompanion {
        let by = signed_in.session().context().principal_id().clone();
        let mut phone = phone(Some(PHONE), &by);
        phone.signed_in = SetterSignIn(Arc::new(signed_in));
        phone.companion.key = CompanionKey {
            owner: CompanionOwner::Nessa,
            view: "simulator".to_owned(),
        };
        phone.companion.words.lends = lends;
        phone
    }

    pub(in crate::product) async fn names(
        state: &ProductRouteState,
        beside: KeptCompanion,
    ) -> Vec<String> {
        let apps = state.accounts.apps.as_ref().unwrap();
        let lent = lent_beside(apps, policy().as_ref(), vec![beside])
            .await
            .unwrap();
        lent.into_iter().map(|one| one.name).collect()
    }

    pub(in crate::product) async fn uses(
        state: &ProductRouteState,
        beside: KeptCompanion,
        name: &str,
        added: Value,
    ) -> Result<Value, UseRefused> {
        uses_while(state, beside, name, added, || Box::pin(async { Ok(None) })).await
    }

    pub(in crate::product) async fn uses_while(
        state: &ProductRouteState,
        beside: KeptCompanion,
        name: &str,
        added: Value,
        may_go_on: impl Fn() -> MayGoOn + Send + Sync + 'static,
    ) -> Result<Value, UseRefused> {
        uses_told(state, beside, name, added, may_go_on, |_| ()).await
    }

    pub(in crate::product) async fn uses_told(
        state: &ProductRouteState,
        beside: KeptCompanion,
        name: &str,
        added: Value,
        may_go_on: impl Fn() -> MayGoOn + Send + Sync + 'static,
        tells: impl Fn(Numbers) + Send + Sync + 'static,
    ) -> Result<Value, UseRefused> {
        let apps = state.accounts.apps.as_ref().unwrap();
        let lent = lent_beside(apps, policy().as_ref(), vec![beside]).await?;
        let one = lent.into_iter().find(|one| one.name == name);
        let Value::Object(added) = added else {
            panic!("a tool takes an object");
        };
        let one = one.ok_or(UseRefused::NotLent)?;
        let tools = LentTools::new(state.clone(), policy());
        let session = tools.session(&one).await?;
        let chat = ConversationId::new(CHAT).unwrap();
        let used = tools.call(&chat, one, session, added, may_go_on, tells);
        used.await
    }

    #[tokio::test]
    async fn spec_lent_003_uses_of_one_plugin_in_one_chat_wait_their_turn() {
        let line = Line::new();
        let (_running, stop) = watch::channel(false);
        let done = |n: usize| async move { Ok(n) };
        let (finish, finished) = tokio::sync::oneshot::channel::<()>();
        let first = in_turn(&line, stop.clone(), async {
            finished.await.unwrap();
            Ok(0)
        });
        tokio::pin!(first);
        assert!(first.as_mut().now_or_never().is_none());
        let mut waiting: Vec<_> = (1..=MOST_CALLS_WAITING)
            .map(|n| Box::pin(in_turn(&line, stop.clone(), done(n))))
            .collect();
        for use_ in &mut waiting {
            assert!(use_.as_mut().now_or_never().is_none());
        }
        let one_more = in_turn(&line, stop.clone(), done(99)).await;
        assert_eq!(one_more, Err(refused("busy")));
        finish.send(()).unwrap();
        assert_eq!(first.await, Ok(0));
        for (n, use_) in waiting.into_iter().enumerate() {
            assert_eq!(use_.await, Ok(n + 1));
        }
    }

    #[tokio::test]
    async fn spec_lent_005_a_use_still_waiting_ends_with_its_session() {
        let line = Line::new();
        let (running, stop) = watch::channel(false);
        let _turn = line.turn.lock().await;
        let waiting = in_turn(&line, stop, async { Ok(()) });
        tokio::pin!(waiting);
        assert!(waiting.as_mut().now_or_never().is_none());
        running.send(true).unwrap();
        assert_eq!(waiting.await, Err(UseRefused::Unavailable));
    }
}
