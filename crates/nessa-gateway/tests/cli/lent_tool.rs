use super::application::{
    lent_tool, LentToolCommand, LentToolsPort, LENT_TOOL_HELP, OUTSIDE_A_CHAT,
};
use crate::mcp_servers::application::LentToolsFailure;
use async_trait::async_trait;
use serde_json::{json, Map, Value};
use std::sync::Mutex;

#[derive(Default)]
struct Chat {
    tools: Vec<Value>,
    asked: Mutex<Vec<(String, Value)>>,
}

#[async_trait]
impl LentToolsPort for Chat {
    async fn ask(&self, operation: &str, arguments: Value) -> Result<Value, LentToolsFailure> {
        let asked = (operation.to_owned(), arguments.clone());
        self.asked.lock().unwrap().push(asked);
        if operation == "list" {
            return Ok(json!({"tools": self.tools}));
        }
        if self
            .tools
            .iter()
            .any(|tool| tool["name"] == arguments["name"])
        {
            return Ok(json!({"answer": {"done": arguments["input"]}}));
        }
        Err(LentToolsFailure::Refused {
            code: "not_lent".into(),
            message: "no such\ntool".into(),
        })
    }
}

fn phones() -> Chat {
    let input = |name: &str, optional: bool| json!({"name": name, "type": "integer", "description": "A point.", "optional": optional});
    Chat {
        tools: vec![
            json!({"name": "phones/tap", "description": "Taps.", "input": [input("x", false), input("times", true)]}),
            json!({"name": "phones/home", "description": "Goes home.", "input": []}),
        ],
        ..Chat::default()
    }
}

fn named(name: &str) -> LentToolCommand {
    LentToolCommand::Named(name.into())
}

#[tokio::test]
async fn spec_lent_006_the_list_has_a_tool_a_line() {
    let printed = lent_tool(Some(&phones()), LentToolCommand::List).await;
    let printed = printed.unwrap();
    assert_eq!(
        printed.output,
        "phones/tap  Taps.\nphones/home  Goes home.\n"
    );
    assert_eq!(printed.note, None);
    let none = lent_tool(Some(&Chat::default()), LentToolCommand::List).await;
    let none = none.unwrap();
    assert_eq!(none.output, "");
    assert!(none.note.is_some());
}

#[tokio::test]
async fn spec_lent_006_a_name_shows_what_it_takes_or_uses_what_takes_nothing() {
    let chat = phones();
    let shown = lent_tool(Some(&chat), named("phones/tap")).await.unwrap();
    assert!(shown.output.contains("  x (integer)  A point.\n"));
    assert!(shown.output.contains("  times (integer, optional)"));
    assert_eq!(chat.asked.lock().unwrap().len(), 1);
    let used = lent_tool(Some(&chat), named("phones/home")).await.unwrap();
    assert_eq!(used.output, "{\"done\":{}}\n");
}

#[tokio::test]
async fn spec_lent_006_a_use_prints_its_answer_and_a_refusal_is_one_line() {
    let chat = phones();
    let input: Map<String, Value> = [("x".to_owned(), json!(3))].into_iter().collect();
    let asks = |name: &str| LentToolCommand::Use {
        name: name.into(),
        input: input.clone(),
    };
    let used = lent_tool(Some(&chat), asks("phones/tap")).await.unwrap();
    assert_eq!(used.output, "{\"done\":{\"x\":3}}\n");
    assert_eq!(
        *chat.asked.lock().unwrap(),
        [(
            "use".to_owned(),
            json!({"name": "phones/tap", "input": {"x": 3}})
        )]
    );
    for gone in [asks("phones/gone"), named("phones/gone")] {
        let refusal = lent_tool(Some(&chat), gone).await.unwrap_err();
        assert_eq!(refusal, "not_lent: no such tool");
    }
}

#[tokio::test]
async fn spec_lent_006_outside_a_chat_only_the_help_works() {
    for command in [LentToolCommand::List, named("phones/tap")] {
        assert_eq!(
            lent_tool(None, command).await,
            Err(OUTSIDE_A_CHAT.to_owned())
        );
    }
    let help = lent_tool(None, LentToolCommand::Help).await.unwrap();
    assert_eq!(help.output, LENT_TOOL_HELP);
}
