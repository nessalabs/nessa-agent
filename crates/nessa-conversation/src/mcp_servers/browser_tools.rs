use nessa_browser_contracts::bridge::{ActBatch, ActStep};
use nessa_browser_contracts::caps::MAX_ACT_STEPS;
use nessa_browser_contracts::identity::{DocumentToken, RequestId, TabId};
use nessa_browser_contracts::page::PageUrl;
use nessa_protocol::conversation::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::application::ConversationService;
use crate::application::{site_host, BrowserRequest};
use crate::domain::BrowserTool;

pub(super) fn is_browser_tool(tool: &str) -> bool {
    tool == BrowserTool::Navigate.name() || tool == BrowserTool::Act.name()
}

pub(super) fn definitions() -> [Value; 2] {
    [
        json!({
            "name": BrowserTool::Navigate.name(),
            "description": "Open a page in one browser tab. Nessa asks the person every time, including when the chat is in full access and when a site rule would allow a read. Allow runs it once. Deny does not. There is no always-allow. A passed deadline answers unconfirmed and does not open the page. The same requestId returns the stored answer and does not open it again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "minLength": 1, "description": "The http or https page to open."},
                    "tab": {"type": "string", "description": "The tab, web:N."},
                    "document": {"type": "string", "description": "The document token the person is shown, doc:N."},
                    "requestId": {"type": "string", "description": "Reuse it to recover the stored answer. A new effect needs a new id."},
                },
                "required": ["url", "tab", "document", "requestId"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true},
        }),
        json!({
            "name": BrowserTool::Act.name(),
            "description": "Click, type, press, scroll, select, or wait in one browser tab. Nessa asks the person every time. Allow runs the steps once. Deny does not. There is no always-allow. A passed deadline answers unconfirmed and does not run the steps. The same requestId returns the stored answer and does not run them again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "site": {"type": "string", "description": "The host the page is on, such as wiki.corp.example."},
                    "tab": {"type": "string"},
                    "document": {"type": "string"},
                    "requestId": {"type": "string"},
                    "readAfter": {"type": "boolean", "description": "Not available. Leave it out."},
                    "steps": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": MAX_ACT_STEPS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "kind": {"type": "string", "enum": ["click", "type", "press", "scroll", "select", "waitForLoad"]},
                                "element": {"type": "integer", "minimum": 1},
                                "text": {"type": "string"},
                                "key": {"type": "string"},
                                "deltaY": {"type": "integer"},
                                "value": {"type": "string"},
                            },
                            "required": ["kind", "element"],
                            "additionalProperties": false,
                        },
                    },
                },
                "required": ["site", "tab", "document", "requestId", "steps"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true},
        }),
    ]
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: &str,
    tool: &str,
    arguments: Value,
    stop: &mut watch::Receiver<bool>,
) -> Result<Value, String> {
    let request = match tool {
        name if name == BrowserTool::Navigate.name() => {
            let args: NavigateArgs = parse(arguments)?;
            let url = PageUrl::parse(&args.url).map_err(|_| "invalid_request".to_owned())?;
            let site = site_host(&url).ok_or_else(|| "invalid_site".to_owned())?;
            BrowserRequest {
                tool: BrowserTool::Navigate,
                site,
                tab: tab(&args.tab)?,
                document: document(&args.document)?,
                request: request_id(&args.request_id)?,
                url: Some(url),
                batch: None,
            }
        }
        name if name == BrowserTool::Act.name() => {
            let args: ActArgs = parse(arguments)?;
            if args.read_after == Some(true) {
                return Err("read_unavailable".to_owned());
            }
            crate::domain::Site::parse(&args.site).ok_or_else(|| "invalid_site".to_owned())?;
            let steps = args.steps.iter().map(step).collect::<Result<Vec<_>, _>>()?;
            let batch =
                ActBatch::try_new(steps, false).map_err(|_| "invalid_request".to_owned())?;
            BrowserRequest {
                tool: BrowserTool::Act,
                site: args.site,
                tab: tab(&args.tab)?,
                document: document(&args.document)?,
                request: request_id(&args.request_id)?,
                url: None,
                batch: Some(batch),
            }
        }
        _ => return Err("invalid_request".to_owned()),
    };
    service.browser_effect(&source, call, request, stop).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct NavigateArgs {
    url: String,
    tab: String,
    document: String,
    request_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ActArgs {
    site: String,
    tab: String,
    document: String,
    request_id: String,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    read_after: Option<bool>,
    steps: Vec<StepArgs>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StepArgs {
    kind: String,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    element: Option<u32>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    text: Option<String>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    key: Option<String>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    delta_y: Option<i32>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    value: Option<String>,
}

fn parse<T: for<'de> Deserialize<'de>>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|_| "parse".to_owned())
}

fn tab(text: &str) -> Result<TabId, String> {
    TabId::parse(text).map_err(|_| "invalid_request".to_owned())
}

fn document(text: &str) -> Result<DocumentToken, String> {
    DocumentToken::parse(text).map_err(|_| "invalid_request".to_owned())
}

fn request_id(text: &str) -> Result<RequestId, String> {
    RequestId::parse(text).map_err(|_| "invalid_request".to_owned())
}

fn step(args: &StepArgs) -> Result<ActStep, String> {
    let element = args.element.unwrap_or(0);
    match args.kind.as_str() {
        "click" => ActStep::click(element).map_err(|_| "invalid_request".to_owned()),
        "type" => ActStep::type_text(element, args.text.as_deref().unwrap_or(""))
            .map_err(|_| "invalid_request".to_owned()),
        "press" => ActStep::press(args.key.as_deref().unwrap_or(""))
            .map_err(|_| "invalid_request".to_owned()),
        "scroll" => {
            ActStep::scroll(args.delta_y.unwrap_or(0)).map_err(|_| "invalid_request".to_owned())
        }
        "select" => ActStep::select(element, args.value.as_deref().unwrap_or(""))
            .map_err(|_| "invalid_request".to_owned()),
        "waitForLoad" => Ok(ActStep::WaitForLoad),
        _ => Err("invalid_request".to_owned()),
    }
}
