use super::*;

struct Showing {
    fixture: Published,
    tools: Tools,
    _release: Box<dyn std::any::Any>,
}

impl Showing {
    async fn new() -> Self {
        let fixture = published().await;
        let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
        let tools = client(&fixture).await;
        Self {
            fixture,
            tools,
            _release: Box::new(release),
        }
    }

    async fn publish(&mut self, name: &str, bytes: &[u8]) -> String {
        fs::write(self.fixture.folder.path().join(name), bytes).unwrap();
        let kept = self.tools.call("publish_file", json!({"path": name})).await;
        kept["structuredContent"]["artifactId"]
            .as_str()
            .unwrap_or_else(|| panic!("{kept}"))
            .to_owned()
    }

    async fn show(&mut self, artifact: &str, target: Value) -> Value {
        let mut ask = json!({
            "kind": "page",
            "page": {"artifactId": artifact, "title": "Tempo tapper", "height": "medium"},
            "fallback": "A tempo tapper.",
        });
        ask.as_object_mut()
            .unwrap()
            .extend(target.as_object().unwrap().clone());
        self.tools.call("show_view", ask).await
    }

    async fn page(&self) -> Value {
        let read = self
            .fixture
            .service
            .read(self.fixture.source.clone(), caller("look"))
            .await
            .unwrap();
        let view = read.messages.iter().flat_map(|said| &said.views).last();
        serde_json::to_value(view.unwrap()).unwrap()["page"].clone()
    }
}

fn code(answer: &Value) -> &str {
    answer["content"][0]["text"].as_str().unwrap()
}

#[tokio::test]
async fn spec_chatview_020_a_card_holds_the_page_as_it_was_when_shown() {
    let mut showing = Showing::new().await;
    let artifact = showing.publish("tap.html", b"<p>one</p>").await;
    let shown = showing.show(&artifact, json!({})).await;
    let shown = &shown["structuredContent"];
    let first = showing.page().await;
    assert_eq!(first["file"]["version"], 1);
    assert_eq!(first["file"]["size"], 10);
    assert_eq!(first["file"]["name"], "tap.html");

    fs::write(
        showing.fixture.folder.path().join("tap.html"),
        b"<p>two!</p>",
    )
    .unwrap();
    let again =
        json!({"path": "tap.html", "artifactId": artifact, "baseVersion": 1, "replace": true});
    let kept = showing.tools.call("publish_file", again).await;
    assert_eq!(kept["structuredContent"]["version"], 2, "{kept}");
    assert_eq!(showing.page().await, first);

    showing
        .show(
            &artifact,
            json!({"viewId": shown["viewId"], "ifRevision": shown["revision"]}),
        )
        .await;
    let changed = showing.page().await;
    assert_eq!(changed["file"]["version"], 2);
    assert_ne!(changed["file"]["digest"], first["file"]["digest"]);

    fs::write(
        showing.fixture.folder.path().join("tap.html"),
        b"<p>three</p>",
    )
    .unwrap();
    let again =
        json!({"path": "tap.html", "artifactId": artifact, "baseVersion": 2, "replace": true});
    showing.tools.call("publish_file", again).await;
    let repeated = showing
        .show(
            &artifact,
            json!({"viewId": shown["viewId"], "ifRevision": shown["revision"]}),
        )
        .await;
    assert_eq!(repeated["structuredContent"]["revision"], 2, "{repeated}");
    assert_eq!(showing.page().await, changed);
}

#[tokio::test]
async fn spec_chatview_020_only_a_small_page_of_this_chat_is_shown() {
    let mut showing = Showing::new().await;
    let text = showing.publish("plan.md", b"# Plan\n").await;
    let large = vec![b' '; 256 * 1024 + 1];
    let large = showing.publish("large.html", &large).await;
    let elsewhere = "0123456789abcdef0123456789abcdef";
    for (artifact, refusal) in [
        (text.as_str(), "page_not_html"),
        (large.as_str(), "page_too_large"),
        (elsewhere, "page_not_found"),
        ("nope", "page_not_found"),
        ("../x", "page_not_found"),
        ("", "page_not_found"),
    ] {
        let answer = showing.show(artifact, json!({})).await;
        assert!(code(&answer).contains(refusal), "{answer}");
    }
}
