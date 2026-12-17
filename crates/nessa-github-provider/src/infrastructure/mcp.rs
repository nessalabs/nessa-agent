use super::contract::{Contract, TOOLS};
use crate::application::provider::{Answer, Failure, GithubProvider, ISSUE_DETAILS};
use nessa_sdk::infrastructure::mcp::{
    answered_protocol_version, NEWEST_INITIALIZE_VERSION, PROTOCOL_VERSIONS,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAX_MESSAGE: usize = 1024 * 1024;
const OLDEST_REVISION: &str = "2025-06-18";
const APP_MIME_TYPE: &str = "text/html;profile=mcp-app";
const ISSUE_DETAILS_HTML: &str = include_str!("issue_details.html");

#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    Closed,
    Refused,
    Output,
}

pub async fn serve<R, W>(
    provider: &GithubProvider,
    contract: &Contract,
    input: R,
    mut output: W,
) -> Stopped
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut lines = input.take(u64::MAX);
    loop {
        let mut line = Vec::new();
        lines.set_limit(MAX_MESSAGE as u64 + 1);
        let read = match lines.read_until(b'\n', &mut line).await {
            Ok(read) => read,
            Err(_) => return Stopped::Refused,
        };
        if read == 0 {
            return Stopped::Closed;
        }
        if line.len() > MAX_MESSAGE {
            return Stopped::Refused;
        }
        let Ok(text) = std::str::from_utf8(&line) else {
            return Stopped::Refused;
        };
        if text.trim().is_empty() {
            continue;
        }
        let Some(reply) = answer(provider, contract, text).await else {
            continue;
        };
        let mut bytes = reply.to_string().into_bytes();
        bytes.push(b'\n');
        if output.write_all(&bytes).await.is_err() || output.flush().await.is_err() {
            return Stopped::Output;
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn within_bound(reply: Value, id: &Value) -> Value {
    if reply.to_string().len() < MAX_MESSAGE {
        reply
    } else {
        result(id, failure(Failure::Unavailable))
    }
}

fn result(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub async fn answer(provider: &GithubProvider, contract: &Contract, text: &str) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(text) else {
        return Some(error(&Value::Null, -32700, "parse error"));
    };
    let id = message.get("id")?.clone();
    if message["jsonrpc"] != "2.0" {
        return Some(error(&id, -32600, "invalid request"));
    }
    let params = &message["params"];
    Some(match message["method"].as_str() {
        Some("initialize") => result(
            &id,
            json!({
                "protocolVersion": revision(params["protocolVersion"].as_str()),
                "capabilities": {"tools": {}, "resources": {}},
                "serverInfo": {"name": "nessa-github-provider", "version": env!("CARGO_PKG_VERSION")},
            }),
        ),
        Some("ping") => result(&id, json!({})),
        Some("tools/list") => result(&id, json!({"tools": tools(contract)})),
        Some("tools/call") => match call(provider, contract, params).await {
            Ok(value) => within_bound(result(&id, value), &id),
            Err(message) => error(&id, -32602, message),
        },
        Some("resources/list") => result(
            &id,
            json!({"resources": [{"uri": ISSUE_DETAILS, "name": "GitHub issue details", "mimeType": APP_MIME_TYPE}]}),
        ),
        Some("resources/read") if params["uri"] == ISSUE_DETAILS => result(
            &id,
            json!({"contents": [{"uri": ISSUE_DETAILS, "mimeType": APP_MIME_TYPE, "text": ISSUE_DETAILS_HTML}]}),
        ),
        Some("resources/read") => error(&id, -32002, "resource not found"),
        _ => error(&id, -32601, "method not found"),
    })
}

fn revision(asked: Option<&str>) -> &'static str {
    let answered = answered_protocol_version(asked);
    let age = |version: &str| PROTOCOL_VERSIONS.iter().position(|known| *known == version);
    if age(answered) > age(OLDEST_REVISION) {
        NEWEST_INITIALIZE_VERSION
    } else {
        answered
    }
}

fn tools(contract: &Contract) -> Vec<Value> {
    TOOLS
        .iter()
        .filter_map(|name| {
            let tool = contract.tools.get(name)?;
            Some(json!({
                "name": name,
                "inputSchema": tool.input_schema,
                "outputSchema": tool.output_schema,
            }))
        })
        .collect()
}

fn structured(value: Value, is_error: bool) -> Value {
    json!({
        "structuredContent": value,
        "content": [{"type": "text", "text": value.to_string()}],
        "isError": is_error,
    })
}

fn failure(failure: Failure) -> Value {
    structured(json!({"code": failure.code()}), true)
}

async fn call(
    provider: &GithubProvider,
    contract: &Contract,
    params: &Value,
) -> Result<Value, &'static str> {
    let name = params["name"].as_str().ok_or("tool name missing")?;
    let tool = contract
        .tools
        .iter()
        .find(|(tool, _)| **tool == name)
        .map(|(_, tool)| tool)
        .ok_or("unknown tool")?;
    let arguments = match &params["arguments"] {
        Value::Null => json!({}),
        other => other.clone(),
    };
    if !tool.input.is_valid(&arguments) {
        return Err("arguments do not match the tool's input schema");
    }
    let answer = dispatch(provider, name, &arguments).await;
    Ok(match answer {
        Ok(value) if tool.output.is_valid(&value) => structured(value, false),
        Ok(_) => failure(Failure::Unavailable),
        Err(code) => failure(code),
    })
}

async fn dispatch(provider: &GithubProvider, name: &str, arguments: &Value) -> Answer {
    let text = |key: &str| arguments[key].as_str().unwrap_or_default();
    match name {
        "provider_describe" => provider.describe(),
        "provider_open" => provider.open(text("scope")).await,
        "provider_changed" => {
            provider
                .changed(text("scope"), arguments["cursor"].as_str())
                .await
        }
        "provider_visible" => {
            provider
                .visible(text("scope"), text("handle"), text("version"))
                .await
        }
        "provider_read" => {
            provider
                .read(text("scope"), text("handle"), text("version"))
                .await
        }
        "provider_comment" => {
            provider
                .comment(text("scope"), text("handle"), text("intent"), text("body"))
                .await
        }
        "provider_react" => {
            let target = &arguments["target"];
            provider
                .react(
                    text("scope"),
                    text("handle"),
                    target["comment"].as_str(),
                    text("reaction"),
                    arguments["on"].as_bool().unwrap_or_default(),
                )
                .await
        }
        _ => Err(Failure::Unsupported),
    }
}
