use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_mcp_servers::application::{
    lent_tool_named, LentToolAnswer, LentToolUse, LentToolWords, LentToolsFailure, LentToolsListed,
    LIST_LENT_TOOLS, USE_LENT_TOOL,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::fmt::Write;
use std::path::PathBuf;

pub const LENT_TOOL_HELP: &str = "nessa tool\nnessa tool NAME\nnessa tool NAME JSON\n\nUses the tools lent to the chat this shell belongs to. It works only in a shell\nthat a chat's agent opened.\n\n  nessa tool            lists the tools, one on a line\n  nessa tool NAME       shows what a tool takes, or uses it when it takes nothing\n  nessa tool NAME JSON  uses it, with a JSON object of what it takes\n\nThe answer is JSON on stdout. A picture in it is saved as a file, and the answer has\nits path. A refusal is one line on stderr, and the command fails.\n";

pub const OUTSIDE_A_CHAT: &str =
    "nessa tool works only in a shell that a Nessa chat's agent opened";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LentToolCommand {
    Help,
    List,
    Named(String),
    Use {
        name: String,
        input: Map<String, Value>,
    },
}

#[async_trait]
pub trait LentToolsPort: Send + Sync {
    async fn ask(&self, operation: &str, arguments: Value) -> Result<Value, LentToolsFailure>;
}

pub trait PictureFiles: Sync {
    fn save(&self, ending: &str, picture: &[u8]) -> Result<PathBuf, String>;
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Printed {
    pub output: String,
    pub note: Option<String>,
}

pub async fn lent_tool(
    chat: Option<&dyn LentToolsPort>,
    pictures: &dyn PictureFiles,
    command: LentToolCommand,
) -> Result<Printed, String> {
    let beside = || chat.ok_or(OUTSIDE_A_CHAT);
    match command {
        LentToolCommand::Help => Ok(printed(LENT_TOOL_HELP.to_owned())),
        LentToolCommand::List => Ok(listed(&lent(beside()?).await?)),
        LentToolCommand::Named(name) => {
            let chat = beside()?;
            let tools = lent(chat).await?;
            let found = lent_tool_named(&name, tools.iter().map(|tool| tool.name.as_str()));
            match found.map(|found| &tools[found]) {
                Some(tool) if !tool.input.is_empty() => Ok(printed(about(tool))),
                _ => used(chat, pictures, name, Map::new()).await,
            }
        }
        LentToolCommand::Use { name, input } => used(beside()?, pictures, name, input).await,
    }
}

fn printed(output: String) -> Printed {
    Printed { output, note: None }
}

async fn lent(chat: &dyn LentToolsPort) -> Result<Vec<LentToolWords>, String> {
    let answer = chat.ask(LIST_LENT_TOOLS, json!({})).await.map_err(said)?;
    Ok(read::<LentToolsListed>(answer)?.tools)
}

async fn used(
    chat: &dyn LentToolsPort,
    pictures: &dyn PictureFiles,
    name: String,
    input: Map<String, Value>,
) -> Result<Printed, String> {
    let asked = json!(LentToolUse { name, input });
    let answer = chat.ask(USE_LENT_TOOL, asked).await.map_err(said)?;
    let LentToolAnswer { answer } = read(answer)?;
    let answer = picture_saved(answer, pictures)?;
    Ok(printed(format!("{answer}\n")))
}

fn picture_saved(mut answer: Value, pictures: &dyn PictureFiles) -> Result<Value, String> {
    let ending = match answer["mediaType"].as_str() {
        Some("image/jpeg") => ".jpg",
        Some("image/png") => ".png",
        _ => return Ok(answer),
    };
    let data = answer["data"].as_str();
    let Some(picture) = data.and_then(|data| STANDARD.decode(data).ok()) else {
        return Ok(answer);
    };
    let path = pictures.save(ending, &picture)?;
    if let Some(fields) = answer.as_object_mut() {
        fields.remove("data");
        fields.insert("path".to_owned(), json!(path));
    }
    Ok(answer)
}

fn read<T: DeserializeOwned>(answer: Value) -> Result<T, String> {
    serde_json::from_value(answer).map_err(|_| said(LentToolsFailure::Unreachable))
}

fn said(failure: LentToolsFailure) -> String {
    let words = failure.to_string();
    words
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn listed(tools: &[LentToolWords]) -> Printed {
    if tools.is_empty() {
        return Printed {
            output: String::new(),
            note: Some("No tools are lent to this chat now.".to_owned()),
        };
    }
    let mut output = String::new();
    for tool in tools {
        let _ = writeln!(output, "{}  {}", tool.name, tool.description);
    }
    printed(output)
}

fn about(tool: &LentToolWords) -> String {
    let mut text = format!(
        "{}  {}\n\nTakes a JSON object:\n",
        tool.name, tool.description
    );
    for input in &tool.input {
        let optional = if input.optional { ", optional" } else { "" };
        let _ = writeln!(
            text,
            "  {} ({}{optional})  {}",
            input.name, input.kind, input.description
        );
    }
    text
}
