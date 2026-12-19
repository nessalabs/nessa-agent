use base64::Engine;
use nessa_browser_contracts::bridge::{ActBatch, ActStep};
use nessa_browser_contracts::caps::MAX_ACT_STEPS;
use nessa_browser_contracts::identity::{DocumentToken, RequestId, TabId};
use nessa_browser_contracts::page::PageUrl;
use nessa_protocol::conversation::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::application::{
    site_host, with_asked, AgentToolRequest, BrowserAnswer, BrowserFailed, BrowserRequest,
    ConversationService,
};
use crate::domain::BrowserTool;
use crate::mcp_servers::infrastructure::MAX_BUILT_IN_LINE_BYTES;

pub(super) fn is_read_tool(name: &str) -> bool {
    name == BrowserTool::Tabs.name()
        || name == BrowserTool::Read.name()
        || name == BrowserTool::Screenshot.name()
}

pub(super) fn is_effect_tool(name: &str) -> bool {
    name == BrowserTool::Navigate.name() || name == BrowserTool::Act.name()
}

pub(super) fn definitions() -> [Value; 5] {
    [
        json!({
            "name": BrowserTool::Navigate.name(),
            "description": "Open a page in one browser tab. Nessa may ask the person first, depending on the chat's access level and the sites they allowed. A denied ask answers denied and does not open the page. A passed deadline answers unconfirmed and does not open the page. The same requestId returns the stored answer and does not open it again.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "minLength": 1, "maxLength": 2048, "description": "The http or https page to open."},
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
            "description": "Click, type, press, scroll, select, or wait in one browser tab. Nessa may ask the person first, depending on the chat's access level and the sites they allowed. A denied ask answers denied and does not run the steps. A passed deadline answers unconfirmed and does not run the steps. The same requestId returns the stored answer and does not run them again.",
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
        json!({
            "name": BrowserTool::Tabs.name(),
            "description": "List the in-app browser tabs this conversation may see. Each site has no query and no fragment. Tabs the conversation may not see are left out. omitted is how many visible tabs did not fit, not how many were withheld.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": BrowserTool::Read.name(),
            "description": "Read the text of one in-app browser tab, and a short list of elements. tab is a tab id from browser_tabs. document is the document token from the previous read of that tab. shape is page (the whole capped text) or diff (empty when the page matches the last read). The result names the site without a query or a fragment.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": {"type": "string", "minLength": 1, "maxLength": 64},
                    "document": {"type": "string", "minLength": 1, "maxLength": 64},
                    "shape": {"type": "string", "enum": ["page", "diff"]},
                    "requestId": {"type": "string", "minLength": 1, "maxLength": 64},
                },
                "required": ["tab"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
        json!({
            "name": BrowserTool::Screenshot.name(),
            "description": "Take a screenshot of one in-app browser tab. tab is a tab id from browser_tabs. document is the document token from the last read of that tab. The image fits the bridge's byte and pixel caps.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tab": {"type": "string", "minLength": 1, "maxLength": 64},
                    "document": {"type": "string", "minLength": 1, "maxLength": 64},
                    "requestId": {"type": "string", "minLength": 1, "maxLength": 64},
                },
                "required": ["tab"],
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false},
        }),
    ]
}

const MAX_NAVIGATE_URL_BYTES: usize = 2_048;

fn navigate_url(text: &str) -> Result<PageUrl, &'static str> {
    if text.len() > MAX_NAVIGATE_URL_BYTES {
        return Err("invalid_request");
    }
    let url = PageUrl::parse(text).map_err(|_| "invalid_request")?;
    if url.as_str().len() > MAX_NAVIGATE_URL_BYTES {
        return Err("invalid_request");
    }
    Ok(url)
}

pub(super) async fn run_effect(
    service: ConversationService,
    source: ConversationId,
    call: &str,
    tool: &str,
    arguments: Value,
    stop: &mut watch::Receiver<bool>,
) -> Result<Value, BrowserFailed> {
    let request = match tool {
        name if name == BrowserTool::Navigate.name() => {
            let args: NavigateArgs = parse(arguments)?;
            let url = navigate_url(&args.url)?;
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
                return Err("read_unavailable".into());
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
        _ => return Err("invalid_request".into()),
    };
    service.browser_effect(&source, call, request, stop).await
}

pub(super) async fn run_read(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Value {
    if let Err(code) = accept_read_arguments(&tool, &arguments) {
        return failed(&code);
    }
    let command = super::conversation_tools::identity(&source, &call, &tool);
    let admitted = match service
        .admit_agent_tool(
            source,
            call.clone(),
            tool.clone(),
            None,
            AgentToolRequest {
                logical: call.clone(),
                command,
            },
            stop.clone(),
        )
        .await
    {
        Ok(admitted) => admitted,
        Err(error) => return failed(&super::conversation_tools::code(error)),
    };
    match service
        .browser_tool(&admitted, &tool, &call, arguments, stop)
        .await
    {
        Ok(BrowserAnswer::Json(value)) => text_answer(value),
        Ok(BrowserAnswer::Image {
            mime,
            bytes,
            asked,
            site,
        }) => image_answer(mime, &bytes, asked, site.as_deref()),
        Err(failure) => failed_with(&failure),
    }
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TabsArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum ReadShapeArg {
    Page,
    Diff,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReadArgs {
    tab: String,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    document: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::mcp_servers::owner_ask::supplied_word"
    )]
    shape: Option<ReadShapeArg>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    request_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ScreenshotArgs {
    tab: String,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    document: Option<String>,
    #[serde(default, deserialize_with = "crate::mcp_servers::owner_ask::supplied")]
    request_id: Option<String>,
}

fn accept_read_arguments(tool: &str, arguments: &Value) -> Result<(), String> {
    if tool == BrowserTool::Tabs.name() {
        let TabsArgs {} = crate::mcp_servers::owner_ask::parse(arguments.clone())?;
        return Ok(());
    }
    if tool == BrowserTool::Read.name() {
        let args: ReadArgs = crate::mcp_servers::owner_ask::parse(arguments.clone())?;
        let _ = (args.tab, args.document, args.shape, args.request_id);
        return Ok(());
    }
    if tool == BrowserTool::Screenshot.name() {
        let args: ScreenshotArgs = crate::mcp_servers::owner_ask::parse(arguments.clone())?;
        let _ = (args.tab, args.document, args.request_id);
        return Ok(());
    }
    Err("invalid_request".into())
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

fn text_answer(value: Value) -> Value {
    let text = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned());
    let envelope = json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": value,
        "isError": false,
    });
    if too_wide(&envelope) {
        failed("tool_result_too_large")
    } else {
        envelope
    }
}

fn image_answer(mime: &str, bytes: &[u8], asked: Option<&str>, site: Option<&str>) -> Value {
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut described = json!({"mime": mime, "bytes": bytes.len()});
    if let Some(asked) = asked {
        described["asked"] = Value::from(asked);
    }
    if let Some(site) = site {
        described["site"] = Value::from(site);
    }
    let envelope = json!({
        "content": [{"type": "image", "mimeType": mime, "data": data}],
        "structuredContent": described,
        "isError": false,
    });
    if too_wide(&envelope) {
        failed("tool_result_too_large")
    } else {
        envelope
    }
}

fn too_wide(envelope: &Value) -> bool {
    serde_json::to_string(envelope)
        .map(|line| line.len() > MAX_BUILT_IN_LINE_BYTES)
        .unwrap_or(true)
}

fn failed(code: &str) -> Value {
    failed_with(&BrowserFailed::from(code.to_owned()))
}

pub(super) fn failed_with(failure: &BrowserFailed) -> Value {
    let mut value = with_asked(json!({"error": failure.code}), failure.asked);
    if let Some(site) = &failure.site {
        value["site"] = Value::from(site.as_str());
    }
    json!({
        "content": [{"type": "text", "text": value.to_string()}],
        "structuredContent": value,
        "isError": true,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn spec_browser_037_a_navigate_address_stays_within_the_published_url_bound() {
        let path = |bytes: usize| format!("https://a.example/{}", "p".repeat(bytes));
        let at_cap = path(super::MAX_NAVIGATE_URL_BYTES - "https://a.example/".len());
        assert_eq!(at_cap.len(), super::MAX_NAVIGATE_URL_BYTES);
        assert!(super::navigate_url(&at_cap).is_ok());
        let over = path(super::MAX_NAVIGATE_URL_BYTES);
        assert_eq!(super::navigate_url(&over).err(), Some("invalid_request"));
        let grows = format!("https://a.example/{}x", "é".repeat(400));
        assert!(grows.len() < super::MAX_NAVIGATE_URL_BYTES);
        assert_eq!(
            super::navigate_url(&grows).err(),
            Some("invalid_request"),
            "the parsed address is held to the bound, not only the text sent"
        );
    }
}
