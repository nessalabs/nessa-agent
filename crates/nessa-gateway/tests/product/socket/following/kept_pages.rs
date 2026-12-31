use super::super::artifacts::{library, without_folders};
use super::*;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::{application::WriteRequest, domain::Place};
use nessa_chat_artifacts::{ChatArtifacts, NewArtifact, MAX_KEPT_PAGES};
use nessa_chat_ports::ChatCaller;

const PAGE: &str = "text/html";

impl SubscriptionFixture {
    fn chat_artifacts(&self) -> &ChatArtifacts {
        self.state.conversation.artifacts.as_ref().unwrap()
    }

    async fn made(&self, name: &str, media_type: &str, bytes: Vec<u8>) -> String {
        let caller = caller(&self.session, name.into());
        let new = NewArtifact {
            name: ArtifactName::new(name).unwrap(),
            media_type: MediaType::parse(media_type).unwrap(),
            bytes,
            place: Place::Top,
        };
        let request = WriteRequest::new(name.to_owned(), name.as_bytes()).unwrap();
        let written = self
            .chat_artifacts()
            .make_artifact(ChatCaller::from(&caller), request, new)
            .await;
        written.unwrap().id.to_string()
    }

    async fn page(&self, name: &str) -> String {
        let html = format!("<p>{name}</p>").into_bytes();
        self.made(&format!("{name}.html"), PAGE, html).await
    }

    async fn keep(&self, artifact: &str, title: &str) -> Value {
        let ask = json!({"requestId": "kept", "artifactId": artifact, "version": 1, "title": title});
        self.call("keptPages.add", ask).await
    }
}

impl Client {
    async fn follow_kept(&mut self, follow: &str) {
        let ask = json!({"followId": follow});
        let answer = self.ask("keptPages.follow", ask).await;
        assert_eq!(answer["ok"], true, "{answer}");
    }

    async fn kept(&mut self, follow: &str) -> Vec<String> {
        let told = self.told(follow).await;
        assert_eq!(told["event"], "follows.changed", "{told}");
        let pages = told["payload"]["change"]["pages"].as_array().unwrap();
        pages
            .iter()
            .map(|page| page["title"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn spec_chatview_027_a_window_hears_each_change_to_the_kept_pages() {
    let inner = library().await;
    let tempo = inner.page("tempo").await;
    let tiles = inner.page("tiles").await;
    let mut client = inner.connect();
    client.follow_kept("kept").await;
    assert!(client.kept("kept").await.is_empty());
    assert_eq!(inner.keep(&tempo, "Tempo").await["ok"], true);
    assert_eq!(client.kept("kept").await, ["Tempo"]);
    assert_eq!(inner.keep(&tiles, " Tiles ").await["ok"], true);
    assert_eq!(client.kept("kept").await, ["Tempo", "Tiles"]);
    let remove = json!({"requestId": "kept", "artifactId": tempo});
    inner.carried_out("keptPages.remove", remove).await;
    assert_eq!(client.kept("kept").await, ["Tiles"]);
    inner.delete_note(&tiles).await;
    assert!(client.kept("kept").await.is_empty());
    client.close().await;
}

#[tokio::test]
async fn spec_chatview_027_only_a_page_that_can_be_shown_is_kept() {
    let inner = library().await;
    let note = inner.note("plan.md").await;
    let page = inner.page("tempo").await;
    let large = vec![b'a'; 256 * 1024 + 1];
    let large = inner.made("large.html", PAGE, large).await;
    let nobodys = ArtifactId::from_bytes([7; 16]).to_string();
    for (artifact, version, title, refused) in [
        (&note, 1, "Plan", "invalid_request"),
        (&large, 1, "Large", "invalid_request"),
        (&page, 1, "  ", "invalid_request"),
        (&page, 2, "Tempo", "artifact_not_found"),
        (&nobodys, 1, "Tempo", "artifact_not_found"),
    ] {
        let ask = json!({"requestId": "kept", "artifactId": artifact, "version": version, "title": title});
        let answer = inner.call("keptPages.add", ask).await;
        assert_eq!(answer["error"]["code"], refused, "{title} {answer}");
    }
    let mut client = inner.connect();
    client.follow_kept("kept").await;
    assert!(client.kept("kept").await.is_empty());
    client.close().await;
}

#[tokio::test]
async fn spec_chatview_027_the_ninth_page_is_refused() {
    let inner = library().await;
    let mut pages = Vec::new();
    for count in 0..=MAX_KEPT_PAGES {
        pages.push(inner.page(&format!("page {count}")).await);
    }
    let (ninth, first) = pages.split_last().unwrap();
    for page in first {
        assert_eq!(inner.keep(page, "Page").await["ok"], true);
    }
    let answer = inner.keep(ninth, "Ninth").await;
    assert_eq!(answer["error"]["code"], "kept_page_limit_reached");
    assert_eq!(inner.keep(&first[0], "Again").await["ok"], true);
    let remove = json!({"requestId": "kept", "artifactId": first[1]});
    inner.carried_out("keptPages.remove", remove).await;
    assert_eq!(inner.keep(ninth, "Ninth").await["ok"], true);
}

#[tokio::test]
async fn spec_chatview_027_kept_pages_are_the_persons_own() {
    let allowed = nessa_types::permissions::person_and(&[]);
    let inner = library().await;
    let page = inner.page("tempo").await;
    assert_eq!(inner.keep(&page, "Tempo").await["ok"], true);
    let other = inner.signed_in_as("someone-else", &allowed).await;
    let mut client = other.connect();
    client.follow_kept("kept").await;
    assert!(client.kept("kept").await.is_empty());
    let answer = other.keep(&page, "Tempo").await;
    assert_eq!(answer["error"]["code"], "artifact_not_found", "{answer}");
    client.close().await;
}

#[tokio::test]
async fn spec_chatview_027_a_paired_device_keeps_and_follows_nothing() {
    let inner = without_folders().await;
    let page = inner.page("tempo").await;
    let inner = inner.with_devices(this_device(true)).with_folders();
    let answer = inner.keep(&page, "Tempo").await;
    assert_eq!(answer["error"]["code"], "not_allowed", "{answer}");
    let answer = inner
        .call("keptPages.remove", json!({"requestId": "kept", "artifactId": page}))
        .await;
    assert_eq!(answer["error"]["code"], "not_allowed", "{answer}");
    let mut client = inner.connect();
    client.follow_kept("kept").await;
    assert_eq!(refusal(&client.told("kept").await), "not_allowed");
    client.close().await;
}
