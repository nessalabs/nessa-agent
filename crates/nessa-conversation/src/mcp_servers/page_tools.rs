use crate::application::{
    AgentPublish, AgentToolRequest, ConversationService, PageAccessAsk, PUBLISH_PAGE_TOOL,
};
use crate::mcp_servers::owner_ask::{parse, supplied, supplied_word};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_publish_core::bounds::{MOST_NAME_BYTES, MOST_NOTE_BYTES};
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

pub(super) fn definitions() -> Vec<Value> {
    vec![json!({
        "name": PUBLISH_PAGE_TOOL,
        "description": "Ask the person to publish an artifact of this chat to its own page on nessa.page, where others can open it. Use it only when they asked for something to be published or shared, or for a published page to be updated. An HTML page is published as an app and a markdown document as a doc. The person sees a card with exactly what would be published and answers it; nothing leaves this computer before they allow it, and this waits up to five minutes. For the first time say access: public (everyone, and name is its address) or private (only people the person invites, sent locked). For an artifact that already has a page leave access, name and together out: it updates that page with the version, and only the person changes who can open it, in its Share box. Answers pageId, the url to give the person, and the version. A page that opens only with its link answers no url: tell the person to copy the link in its Share box. declined means nothing was published because they said no or want to change something in the Share box first: do not ask again unless they say so. no_answer means nobody answered. publish_unconfirmed means it may or may not be live: tell the person, and do not publish again. Refused: artifact_not_found, not_publishable (not HTML or markdown), access_needed (a first publish without access), access_is_the_persons (access, name or together for an artifact that has a page), address_taken, username_needed, account_key_missing, vault_locked, nessa_cloud_not_connected, page_limit_reached, page_too_large, stale_change (the page changed while they were asked, or what another builder published is not in this version yet: tell the person, who merges the two in its Share box), not_allowed (who answered may not publish), lease_ended (your turn ended).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "artifactId": {"type": "string", "minLength": 32, "maxLength": 32, "pattern": "^[0-9a-f]{32}$", "description": "The artifact, as publish_file or list_artifacts answered it."},
                "version": {"type": "integer", "minimum": 1, "maximum": ArtifactId::MAX_VERSIONS, "description": "The version to publish. Leave it out for the newest."},
                "note": {"type": "string", "minLength": 1, "maxLength": MOST_NOTE_BYTES, "description": "What changed, in a few words."},
                "access": {"type": "string", "enum": ["public", "private"], "description": "Who can open it, the first time only."},
                "name": {"type": "string", "minLength": 1, "maxLength": MOST_NAME_BYTES, "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$", "description": "The first part of a public page's address."},
                "together": {"type": "boolean", "description": "Whether people use it together, live. The first time only; off when left out."},
            },
            "required": ["artifactId"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true},
    })]
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Access {
    Public,
    Private,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublishPage {
    artifact_id: String,
    #[serde(default, deserialize_with = "supplied")]
    version: Option<u32>,
    #[serde(default, deserialize_with = "supplied")]
    note: Option<String>,
    #[serde(default, deserialize_with = "supplied_word")]
    access: Option<Access>,
    #[serde(default, deserialize_with = "supplied")]
    name: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    together: Option<bool>,
}

fn asked(page: PublishPage) -> Result<AgentPublish, String> {
    let artifact = ArtifactId::parse(&page.artifact_id).map_err(|_| "invalid_request")?;
    Ok(AgentPublish {
        artifact,
        version: page.version,
        note: page.note,
        access: page.access.map(|access| match access {
            Access::Public => PageAccessAsk::Public,
            Access::Private => PageAccessAsk::Private,
        }),
        name: page.name,
        together: page.together,
    })
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let publish = asked(parse(arguments)?)?;
    let command = super::conversation_tools::identity(&source, &call, PUBLISH_PAGE_TOOL);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            PUBLISH_PAGE_TOOL.to_owned(),
            None,
            AgentToolRequest {
                logical: call.clone(),
                command,
            },
            stop.clone(),
        )
        .await
        .map_err(super::conversation_tools::code)?;
    let published = service.publish_page(admitted, publish, &call, stop).await?;
    Ok(json!({
        "pageId": published.page,
        "url": published.url,
        "version": published.version,
    }))
}
