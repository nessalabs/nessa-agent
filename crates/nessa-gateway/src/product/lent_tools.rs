use nessa_app_package::{lent_call_params, InputRefused, LentTool};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AgentAsk;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_installed_apps::application::InstalledApps;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{Map, Value};

use super::app_session::{self, session_of_app};
use super::session_journal::SocketJournal;
use super::state::ProductRouteState;
use crate::conversation::application::{CompanionOwner, KeptCompanion};
use nessa_session_view::domain::ConversationId;

const CLIENT: &str = "lent-tool";

#[derive(Clone)]
pub struct LentTools {
    state: ProductRouteState,
}

#[derive(Clone, Debug)]
pub struct Lent {
    pub name: String,
    pub tool: LentTool,
    place: Option<String>,
    organization: OrganizationId,
    principal: PrincipalId,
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
        Self { state }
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
    ) -> Result<Value, UseRefused> {
        let lent = self.lent_to(chat).await?;
        let one = lent.into_iter().find(|one| one.name == name);
        self.call(chat, one.ok_or(UseRefused::NotLent)?, added)
            .await
    }

    async fn call(
        &self,
        chat: &ConversationId,
        lent: Lent,
        added: Map<String, Value>,
    ) -> Result<Value, UseRefused> {
        let params = lent_call_params(&lent.tool, lent.place.as_deref(), added)
            .map_err(UseRefused::Input)?;
        let session = session_of_app(&self.state, &lent.organization, &lent.principal)
            .await
            .map_err(|error| match error {
                AccessError::Unavailable => UseRefused::Unavailable,
                _ => refused("not_allowed"),
            })?;
        let asked_by = AgentAsk {
            chat: chat.to_string(),
            tool: lent.name,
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
    let place = &beside.companion.words.at;
    tools
        .into_iter()
        .filter(|tool| !tool.needs_place() || place.is_some())
        .map(|tool| Lent {
            name: format!("{}/{}", app.as_str(), tool.name()),
            tool,
            place: place.clone(),
            organization: beside.organization.clone(),
            principal: beside.set_by.clone(),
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
        let app = ExtensionAppId::new("notes").unwrap();
        let apps = state.accounts.apps.as_ref().unwrap();
        let tools = apps.lent_by(&[(app.clone(), "phone".to_owned())]).await;
        let tools = tools.unwrap().remove(0);
        let mut lent = lent(&app, &beside, tools).into_iter();
        let one = lent.find(|one| one.name == name);
        let Value::Object(added) = added else {
            panic!("a tool takes an object");
        };
        LentTools::new(state.clone())
            .call(
                &ConversationId::new(CHAT).unwrap(),
                one.ok_or(UseRefused::NotLent)?,
                added,
            )
            .await
    }
}
