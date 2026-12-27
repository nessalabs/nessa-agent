use super::relay::{read_line, write_line, Answer, Hello, Refusal, ANSWER_TIMEOUT};
use crate::mcp_servers::application::{LentToolsFailure, LENT_TOOLS_SERVER};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, BufReader};

const MAX_ANSWER_BYTES: u64 = 16 * 1024 * 1024;

pub async fn ask_lent_tools(
    connection: impl AsyncRead + AsyncWrite + Unpin,
    pass: &str,
    operation: &str,
    arguments: Value,
) -> Result<Value, LentToolsFailure> {
    let (from_gateway, mut to_gateway) = tokio::io::split(connection);
    let mut from_gateway = BufReader::new(from_gateway);
    let hello = Hello {
        server: LENT_TOOLS_SERVER.into(),
        configuration: String::new(),
        session: pass.into(),
    };
    write_line(&mut to_gateway, &hello)
        .await
        .map_err(|_| LentToolsFailure::Unreachable)?;
    let said = nessa_timer::clock::timeout(ANSWER_TIMEOUT, read_line::<Answer>(&mut from_gateway))
        .await
        .ok()
        .flatten();
    match said {
        Some(Answer::Accepted) => {}
        Some(Answer::Refused {
            reason: Refusal::UnknownSession,
            ..
        }) => return Err(LentToolsFailure::PassEnded),
        Some(Answer::Refused { .. }) | None => return Err(LentToolsFailure::Unreachable),
    }
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": operation, "arguments": arguments},
    });
    write_line(&mut to_gateway, &request)
        .await
        .map_err(|_| LentToolsFailure::Unreachable)?;
    let mut line = Vec::new();
    from_gateway
        .take(MAX_ANSWER_BYTES)
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| LentToolsFailure::Unreachable)?;
    if line.len() as u64 == MAX_ANSWER_BYTES && line.last() != Some(&b'\n') {
        return Err(LentToolsFailure::AnswerTooLarge);
    }
    answered(&line)
}

fn answered(line: &[u8]) -> Result<Value, LentToolsFailure> {
    let mut answer: Value =
        serde_json::from_slice(line).map_err(|_| LentToolsFailure::Unreachable)?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    if let Some(error) = answer.get("error") {
        return Err(LentToolsFailure::Refused {
            code: "invalid_request".to_owned(),
            message: text(&error["message"]),
        });
    }
    let content = answer["result"]["structuredContent"].take();
    if answer["result"]["isError"] == false {
        return Ok(content);
    }
    Err(LentToolsFailure::Refused {
        code: text(&content["code"]),
        message: text(&content["message"]),
    })
}
