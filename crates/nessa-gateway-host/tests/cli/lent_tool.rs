use super::application::{
    lent_tool, LentToolCommand, LentToolsPort, PictureFiles, LENT_TOOL_HELP, OUTSIDE_A_CHAT,
};
#[cfg(unix)]
use super::infrastructure::TemporaryPictures;
use async_trait::async_trait;
use nessa_mcp_servers::application::LentToolsFailure;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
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

type Picture = (String, Vec<u8>);

#[derive(Default)]
struct Saved(Mutex<Vec<Picture>>);

impl PictureFiles for Saved {
    fn save(&self, ending: &str, picture: &[u8]) -> Result<PathBuf, String> {
        let mut saved = self.0.lock().unwrap();
        saved.push((ending.to_owned(), picture.to_vec()));
        Ok("/tmp/one.jpg".into())
    }
}

struct Answers(Value);

#[async_trait]
impl LentToolsPort for Answers {
    async fn ask(&self, _: &str, _: Value) -> Result<Value, LentToolsFailure> {
        Ok(json!({ "answer": self.0 }))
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
    let printed = lent_tool(Some(&phones()), &Saved::default(), LentToolCommand::List).await;
    let printed = printed.unwrap();
    assert_eq!(
        printed.output,
        "phones/tap  Taps.\nphones/home  Goes home.\n"
    );
    assert_eq!(printed.note, None);
    let none = lent_tool(
        Some(&Chat::default()),
        &Saved::default(),
        LentToolCommand::List,
    )
    .await;
    let none = none.unwrap();
    assert_eq!(none.output, "");
    assert!(none.note.is_some());
}

#[tokio::test]
async fn spec_lent_006_a_name_shows_what_it_takes_or_uses_what_takes_nothing() {
    let chat = phones();
    let shown = lent_tool(Some(&chat), &Saved::default(), named("phones/tap"))
        .await
        .unwrap();
    assert!(shown.output.contains("  x (integer)  A point.\n"));
    assert!(shown.output.contains("  times (integer, optional)"));
    assert_eq!(chat.asked.lock().unwrap().len(), 1);
    let own = lent_tool(Some(&chat), &Saved::default(), named("tap")).await;
    assert_eq!(own.unwrap(), shown);
    chat.asked.lock().unwrap().pop();
    let used = lent_tool(Some(&chat), &Saved::default(), named("phones/home"))
        .await
        .unwrap();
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
    let used = lent_tool(Some(&chat), &Saved::default(), asks("phones/tap"))
        .await
        .unwrap();
    assert_eq!(used.output, "{\"done\":{\"x\":3}}\n");
    assert_eq!(
        *chat.asked.lock().unwrap(),
        [(
            "use".to_owned(),
            json!({"name": "phones/tap", "input": {"x": 3}})
        )]
    );
    for gone in [asks("phones/gone"), named("phones/gone")] {
        let refusal = lent_tool(Some(&chat), &Saved::default(), gone)
            .await
            .unwrap_err();
        assert_eq!(refusal, "not_lent: no such tool");
    }
}

#[tokio::test]
async fn spec_lent_006_outside_a_chat_only_the_help_works() {
    for command in [LentToolCommand::List, named("phones/tap")] {
        assert_eq!(
            lent_tool(None, &Saved::default(), command).await,
            Err(OUTSIDE_A_CHAT.to_owned())
        );
    }
    let help = lent_tool(None, &Saved::default(), LentToolCommand::Help)
        .await
        .unwrap();
    assert_eq!(help.output, LENT_TOOL_HELP);
}

#[tokio::test]
async fn spec_lent_006_a_picture_is_saved_and_its_path_stands_for_it() {
    let look = || LentToolCommand::Use {
        name: "nessa/look".into(),
        input: Map::new(),
    };
    let saved = Saved::default();
    let shown = Answers(json!({"mediaType": "image/jpeg", "data": "aGk="}));
    let used = lent_tool(Some(&shown), &saved, look()).await.unwrap();
    let told: Value = serde_json::from_str(&used.output).unwrap();
    let path = json!({"mediaType": "image/jpeg", "path": "/tmp/one.jpg"});
    assert_eq!(told, path);
    assert_eq!(
        *saved.0.lock().unwrap(),
        [(".jpg".to_owned(), b"hi".to_vec())]
    );
    for other in [
        json!({"mediaType": "text/html", "data": "aGk="}),
        json!({"mediaType": "image/png", "data": "not base64!"}),
        json!({"mediaType": "image/png"}),
        json!([1]),
    ] {
        let used = lent_tool(Some(&Answers(other.clone())), &saved, look()).await;
        assert_eq!(used.unwrap().output, format!("{other}\n"));
    }
    assert_eq!(saved.0.lock().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn spec_lent_006_a_saved_picture_is_a_new_file_only_its_person_reads() {
    use std::os::unix::fs::PermissionsExt;

    let [first, second] = [b"one", b"two"].map(|one| TemporaryPictures.save(".png", one).unwrap());
    assert_ne!(first, second);
    assert_eq!(std::fs::read(&first).unwrap(), b"one");
    assert!(first.to_string_lossy().ends_with(".png"));
    let mode = std::fs::metadata(&first).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    for one in [first, second] {
        std::fs::remove_file(one).unwrap();
    }
}
