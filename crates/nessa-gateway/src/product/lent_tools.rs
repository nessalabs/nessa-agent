use nessa_app_package::{lent_call_params, InputRefused, LentTool};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AgentAsk, ScopedAppSession};
use nessa_auth::domain::PrincipalId;
use nessa_installed_apps::application::InstalledApps;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_identity::ExtensionAppId;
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
use crate::conversation::application::{CompanionOwner, KeptCompanion};
use nessa_session_view::domain::ConversationId;

const CLIENT: &str = "lent-tool";
const NOT_LENT: &str = "not_lent";
const UNAVAILABLE: &str = "unavailable";

#[derive(Clone)]
pub struct LentTools {
    state: ProductRouteState,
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
    beside: KeptCompanion,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UseRefused {
    NotLent,
    Input(InputRefused),
    Unavailable,
    Call { code: String, message: String },
}

impl LentTools {
    pub fn new(state: ProductRouteState) -> Self {
        Self {
            state,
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
        lent_beside(apps, standing).await
    }

    pub async fn use_tool(
        &self,
        chat: &ConversationId,
        name: &str,
        added: Map<String, Value>,
        stop: watch::Receiver<bool>,
    ) -> Result<Value, UseRefused> {
        let asked = self.one(chat, name).await?;
        let line = self.line(chat, &asked.beside.set_by);
        let stopped = stop.clone();
        in_turn(&line, stop, async {
            let session = self.session(&asked).await?;
            let now = self.one(chat, name).await?;
            if now.beside.set_by != asked.beside.set_by {
                return Err(UseRefused::NotLent);
            }
            let service = self.state.conversation.service.clone();
            let (of, read) = (chat.clone(), now.beside.clone());
            let may_go_on = move || -> MayGoOn {
                let (service, of) = (service.clone(), of.clone());
                let (read, stopped) = (read.clone(), stopped.clone());
                Box::pin(async move {
                    let service = service.ok_or(NOT_LENT)?;
                    let steady = service
                        .companion_lends_steady(&of, &read)
                        .await
                        .map_err(|_| UNAVAILABLE)?
                        .ok_or(NOT_LENT)?;
                    if *stopped.borrow() {
                        return Err(UNAVAILABLE);
                    }
                    Ok(Some(steady))
                })
            };
            self.call(chat, now, session, added, may_go_on).await
        })
        .await
    }

    async fn one(&self, chat: &ConversationId, name: &str) -> Result<Lent, UseRefused> {
        let mut lent = self.lent_to(chat).await?.into_iter();
        lent.find(|one| one.name == name).ok_or(UseRefused::NotLent)
    }

    fn line(&self, chat: &ConversationId, app: &PrincipalId) -> Arc<Line> {
        let mut lines = self.lines.lock().expect("lines of lent tools");
        lines.retain(|_, line| Arc::strong_count(line) > 1);
        let line = lines.entry((chat.to_string(), app.clone()));
        line.or_insert_with(|| Arc::new(Line::new())).clone()
    }

    async fn session(&self, lent: &Lent) -> Result<ScopedAppSession, UseRefused> {
        session_of_app(&self.state, &lent.beside.organization, &lent.beside.set_by)
            .await
            .map_err(|error| match error {
                AccessError::Unavailable => UseRefused::Unavailable,
                _ => refused("not_allowed"),
            })
    }

    async fn call(
        &self,
        chat: &ConversationId,
        lent: Lent,
        session: ScopedAppSession,
        added: Map<String, Value>,
        may_go_on: impl Fn() -> MayGoOn + Send + Sync + 'static,
    ) -> Result<Value, UseRefused> {
        let place = lent.beside.companion.words.at.as_deref();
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
        };
        let journal = SocketJournal::lent(&self.state, &session, asked_by);
        let frame = RequestFrame {
            kind: "req".to_owned(),
            id: uuid::Uuid::new_v4().to_string(),
            method: lent.tool.method().to_owned(),
            params: Value::Object(params),
        };
        let answer = app_session::call_once(&self.state, session, journal, CLIENT, frame)
            .await
            .map_err(refused)?;
        answered(answer)
    }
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
    standing: Vec<KeptCompanion>,
) -> Result<Vec<Lent>, UseRefused> {
    let (views, beside): (Vec<_>, Vec<_>) = standing
        .into_iter()
        .filter_map(|one| match one.companion.key.owner.clone() {
            CompanionOwner::App(app) => Some(((app, one.companion.key.view.clone()), one)),
            CompanionOwner::Nessa => None,
        })
        .unzip();
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let tools = apps
        .lent_by(&views)
        .await
        .map_err(|_| UseRefused::Unavailable)?;
    let each = views.into_iter().zip(beside).zip(tools);
    Ok(each
        .flat_map(|(((app, _), beside), tools)| lent(&app, &beside, tools))
        .collect())
}

fn lent(app: &ExtensionAppId, beside: &KeptCompanion, tools: Vec<LentTool>) -> Vec<Lent> {
    let placed = beside.companion.words.at.is_some();
    tools
        .into_iter()
        .filter(|tool| !tool.needs_place() || placed)
        .map(|tool| Lent {
            name: format!("{}/{}", app.as_str(), tool.name()),
            tool,
            beside: beside.clone(),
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
            code: error.code,
            message: error.message,
        }),
        None => Ok(frame.payload.unwrap_or(Value::Null)),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::conversation::application::{Companion, CompanionKey, CompanionWords};
    use futures_util::FutureExt;
    use nessa_auth::domain::OrganizationId;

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
                },
            },
            set_by: set_by.clone(),
            set_for: PrincipalId::new("owner").unwrap(),
            organization: OrganizationId::new("organization").unwrap(),
        }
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
        let app = ExtensionAppId::new("notes").unwrap();
        let apps = state.accounts.apps.as_ref().unwrap();
        let tools = apps.lent_by(&[(app.clone(), "phone".to_owned())]).await;
        let tools = tools.unwrap().remove(0);
        let mut lent = lent(&app, &beside, tools).into_iter();
        let one = lent.find(|one| one.name == name);
        let Value::Object(added) = added else {
            panic!("a tool takes an object");
        };
        let one = one.ok_or(UseRefused::NotLent)?;
        let tools = LentTools::new(state.clone());
        let session = tools.session(&one).await?;
        let chat = ConversationId::new(CHAT).unwrap();
        tools.call(&chat, one, session, added, may_go_on).await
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
