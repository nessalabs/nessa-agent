use std::path::Path;
use std::sync::{Arc, OnceLock};

use nessa_bookmarks::application::{By, ByAgent, PeoplesBookmarks};
use nessa_bookmarks::domain::{
    Owner, Step, MAX_ADDRESS_CHARACTERS, MAX_ID_CHARACTERS, MAX_NAME_CHARACTERS, MAX_STEPS,
};
use nessa_bookmarks_store::{CedarBookmarkPolicy, SqlBookmarks};
use nessa_contract_desk::shapes::BookmarkStep;
use nessa_conversation::application::{
    ConversationError, CHANGE_BOOKMARKS_TOOL, READ_BOOKMARKS_TOOL,
};
use nessa_gateway_desk::bookmarks::wire;
use nessa_gateway_frame::Refused as NotDone;
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::conversation::application::{derived_id, AgentToolRequest, ConversationService};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};

const SERVER_NAME: &str = "nessa-bookmarks";
const LIST: &str = "list_bookmarks";
const CHANGE: &str = "change_bookmarks";
const PAGE_BYTES: usize = nessa_sdk::tools::MAX_STRUCTURED_RESULT_BYTES / 2 - 512;

pub(super) fn compose(namespace: &Path) -> Option<Arc<PeoplesBookmarks>> {
    let Ok(policy) = CedarBookmarkPolicy::new() else {
        tracing::error!("bookmarks are off this run: their policy could not be read");
        return None;
    };
    match SqlBookmarks::open(&namespace.join("bookmarks.sqlite3")) {
        Ok(store) => Some(PeoplesBookmarks::new(Arc::new(store), Arc::new(policy))),
        Err(error) => {
            tracing::error!(
                ?error,
                "bookmarks are off this run: the store could not be opened"
            );
            None
        }
    }
}

pub(super) struct BookmarkTools {
    bookmarks: Option<Arc<PeoplesBookmarks>>,
    conversations: OnceLock<ConversationService>,
}

impl BookmarkTools {
    pub(super) fn new(bookmarks: Option<Arc<PeoplesBookmarks>>) -> Arc<Self> {
        Arc::new(Self {
            bookmarks,
            conversations: OnceLock::new(),
        })
    }

    pub(super) fn attach(&self, service: ConversationService) {
        assert!(
            self.conversations.set(service).is_ok(),
            "conversations wired once"
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListInput {
    after: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChangeInput {
    steps: Vec<Value>,
    if_revision: Option<u64>,
}

#[derive(Debug)]
enum Request {
    List { after: Option<String> },
    Change { steps: Vec<Step>, over: Option<u64> },
}

fn refused(code: &str) -> Value {
    json!({ "error": code })
}

fn unreadable(step: usize, why: &str) -> Value {
    json!({ "error": "invalid_request", "step": step, "why": why })
}

fn step(at: usize, mut asked: Value, command: &str) -> Result<BookmarkStep, Value> {
    if let Some(asked) = asked.as_object_mut() {
        if asked.get("kind").is_some_and(|kind| kind == "add") {
            let made_up = || json!(derived_id(&(command, at)));
            asked.entry("itemId").or_insert_with(made_up);
        }
    }
    serde_json::from_value(asked).map_err(|why| unreadable(at, &why.to_string()))
}

fn parsed(tool: &str, arguments: Value, command: &str) -> Result<Request, Value> {
    let invalid =
        |why: serde_json::Error| json!({ "error": "invalid_request", "why": why.to_string() });
    match tool {
        LIST => {
            let ListInput { after } = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::List { after })
        }
        CHANGE => {
            let input: ChangeInput = serde_json::from_value(arguments).map_err(invalid)?;
            let steps = input.steps.into_iter().enumerate();
            let steps = steps.map(|(at, asked)| step(at, asked, command));
            let steps = wire::steps(steps.collect::<Result<_, _>>()?);
            let steps = steps.map_err(|why| match why.step {
                Some(step) => unreadable(
                    step,
                    "Look at what this kind of step takes, at the length of its name, and that its url is a web address.",
                ),
                None => json!({
                    "error": "invalid_request",
                    "why": format!("Send 1 to {MAX_STEPS} steps."),
                }),
            })?;
            Ok(Request::Change {
                steps,
                over: input.if_revision,
            })
        }
        _ => Err(refused("invalid_request")),
    }
}

fn not_changed(problem: nessa_bookmarks::application::ChangeProblem) -> Value {
    let (why, step) = wire::refusal(problem);
    let mut told = match why {
        NotDone::Because(code) => refused(code.code()),
        NotDone::Shared(SharedRefusal::RevisionMoved { revision }) => json!({
            "error": "revision_moved",
            "revision": revision,
            "why": "The bookmarks changed since you read them. Read them again and plan the steps on what is there now.",
        }),
        NotDone::Shared(shared) => refused(shared.code()),
        NotDone::Unknown(code) => refused(code.code()),
        NotDone::UnknownShared(shared) => refused(shared.code()),
    };
    if let Some(step) = step {
        told["step"] = json!(step);
    }
    told
}

struct Call {
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
}

fn not_admitted(why: &ConversationError) -> Value {
    match why {
        ConversationError::NotFound => json!({
            "error": "not_allowed",
            "why": "Bookmarks are the person's own: they can be read and changed only in a turn that person started, in their own chat.",
        }),
        other => {
            tracing::warn!(?other, "a bookmark tool was not admitted");
            refused(SharedRefusal::Unavailable.code())
        }
    }
}

async fn answered(
    service: ConversationService,
    bookmarks: Arc<PeoplesBookmarks>,
    asked: Call,
) -> Result<Value, Value> {
    let command = derived_id(&(asked.source.to_string(), &asked.call, &asked.tool));
    let request = parsed(&asked.tool, asked.arguments, &command)?;
    let label = match request {
        Request::List { .. } => READ_BOOKMARKS_TOOL,
        Request::Change { .. } => CHANGE_BOOKMARKS_TOOL,
    };
    let names = AgentToolRequest {
        logical: asked.call.clone(),
        command: command.clone(),
    };
    let admitted = service
        .admit_agent_tool(
            asked.source,
            asked.call,
            label.to_owned(),
            None,
            names,
            asked.stop,
        )
        .await
        .map_err(|why| not_admitted(&why))?;
    let person = admitted.owned_by().ok_or_else(|| refused("not_allowed"))?;
    let owner = Owner {
        organization: admitted.caller().organization_id.as_str().into(),
        person: person.as_str().into(),
    };
    let by = By {
        who: admitted.asked_of().as_str().into(),
        request: command,
        agent: Some(ByAgent {
            chat: admitted.conversation().to_string(),
            turn: admitted.execution().to_owned(),
        }),
    };
    act(&bookmarks, &owner, &by, request).await
}

async fn act(
    bookmarks: &PeoplesBookmarks,
    owner: &Owner,
    by: &By,
    request: Request,
) -> Result<Value, Value> {
    match request {
        Request::List { after } => {
            let kept = bookmarks.read(owner).await;
            let kept = kept.map_err(|why| not_changed(why.into()))?;
            let page = wire::page(&kept, after.as_deref(), PAGE_BYTES);
            let page = page.map_err(|why| refused(why.code()))?;
            Ok(json!(page))
        }
        Request::Change { steps, over } => {
            let done = bookmarks.change(owner, by, over, steps).await;
            Ok(json!(wire::changed(done.map_err(not_changed)?)))
        }
    }
}

impl BuiltInServer for BookmarkTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["bookmarks/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        let id = |description: &str| {
            json!({
                "type": "string",
                "pattern": format!("^[A-Za-z0-9_-]{{1,{MAX_ID_CHARACTERS}}}$"),
                "description": description,
            })
        };
        vec![
            json!({
                "name": LIST,
                "description": "The person's bookmarks from Nessa's browser, with their folders. Each folder is followed by all it holds, in the person's order. One without a url is a folder; folderId says which folder a thing is in. When the answer has next, call again with after set to it for the rest.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "after": {"type": "string", "description": "The next of the answer before."},
                    },
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            }),
            json!({
                "name": CHANGE,
                "description": "Add, rename, move and delete the person's bookmarks and folders. The steps are made in order, all of them or none, and the person's Bookmarks page shows them at once. To organize, list the bookmarks first, then add the folders with ids you make up and move bookmarks into them in the same call. Each address is kept once: adding one that is there makes no second bookmark, and held says which one it is. Deleting a folder deletes all it holds, so move out what should stay. Delete only what the person asked you to.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "steps": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": MAX_STEPS,
                            "items": {
                                "type": "object",
                                "properties": {
                                    "kind": {"type": "string", "enum": ["add", "rename", "move", "delete"]},
                                    "itemId": id("The bookmark or folder. For add: a new id you make up, so later steps can use it."),
                                    "name": {"type": "string", "maxLength": MAX_NAME_CHARACTERS, "description": "For add and rename."},
                                    "url": {"type": "string", "maxLength": MAX_ADDRESS_CHARACTERS, "description": "For add: the page's http or https address. Leave it out to make a folder."},
                                    "folderId": id("For add and move: the folder it goes into. Leave it out for the top."),
                                    "beforeId": id("For add and move: the item in that folder it goes in front of. Leave it out to put it last."),
                                },
                                "required": ["kind"],
                                "additionalProperties": false,
                            },
                        },
                        "ifRevision": {"type": "integer", "minimum": 0, "description": "The revision you read. The change is refused when the bookmarks have changed since."},
                    },
                    "required": ["steps"],
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false},
            }),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let service = self.conversations.get().cloned();
        let bookmarks = self.bookmarks.clone();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(service), Some(bookmarks), Ok(source)) = (service, bookmarks, source) else {
                return answer(Err(refused("unavailable"))).into();
            };
            let asked = Call {
                source,
                call,
                tool,
                arguments,
                stop,
            };
            answer(answered(service, bookmarks, asked).await).into()
        })
    }
}

fn answer(result: Result<Value, Value>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(why) => {
            json!({"isError": true, "content": [{"type": "text", "text": why.to_string()}]})
        }
    }
}

#[cfg(test)]
#[path = "../../tests/composition/bookmark_tools.rs"]
mod tests;
