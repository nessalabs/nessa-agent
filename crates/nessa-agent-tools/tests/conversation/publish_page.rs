use super::*;
use async_trait::async_trait;
use nessa_conversation::application::{
    AgentPages, AgentPublish, AgentPublished, NotPublished, ReadyToPublish, ReviewAnswer,
    ReviewAnswerer, ALLOW, DENY,
};
use nessa_session_view::view::{
    ConversationPermission, ConversationPublishAccess, ConversationPublishAsk,
    ConversationPublishKind,
};
use std::sync::Mutex;

#[derive(Default)]
struct Pages {
    refuses: Mutex<Option<&'static str>>,
    prepared: Mutex<Vec<AgentPublish>>,
    published: Mutex<Vec<(ReadyToPublish, String, ReviewAnswerer)>>,
    asked: Mutex<Vec<ReadyToPublish>>,
    not_published: Mutex<Vec<NotPublished>>,
}

#[async_trait]
impl AgentPages for Pages {
    async fn asked(
        &self,
        _caller: &ConversationCaller,
        _agent: &str,
        ready: &ReadyToPublish,
    ) -> Result<(), String> {
        self.asked.lock().unwrap().push(ready.clone());
        Ok(())
    }

    async fn not_published(
        &self,
        _caller: &ConversationCaller,
        _agent: &str,
        _ready: &ReadyToPublish,
        why: &NotPublished,
    ) {
        self.not_published.lock().unwrap().push(why.clone());
    }

    async fn prepare(
        &self,
        _caller: &ConversationCaller,
        publish: AgentPublish,
        version: u32,
    ) -> Result<ReadyToPublish, String> {
        if let Some(code) = *self.refuses.lock().unwrap() {
            return Err(code.to_owned());
        }
        self.prepared.lock().unwrap().push(publish.clone());
        Ok(ReadyToPublish {
            account: "user_1".into(),
            shown: ConversationPublishAsk {
                artifact_id: publish.artifact.to_string(),
                version,
                title: "plan.md".into(),
                kind: ConversationPublishKind::Doc,
                access: ConversationPublishAccess::Public,
                name: publish.name,
                together: false,
                page_id: None,
                url: Some("https://trip-person.nessa.page/".into()),
                taken_down: false,
                note: publish.note,
            },
            change: None,
        })
    }

    async fn publish(
        &self,
        _caller: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        approved: &ReviewAnswerer,
        _stop: tokio::sync::watch::Receiver<bool>,
    ) -> Result<AgentPublished, String> {
        self.published
            .lock()
            .unwrap()
            .push((ready.clone(), agent.to_owned(), approved.clone()));
        Ok(AgentPublished {
            page: "page_00000000000000000000000000000001".into(),
            url: Some("https://trip-person.nessa.page/".into()),
            version: ready.shown.version,
        })
    }
}

struct Asking {
    fixture: Published,
    pages: Arc<Pages>,
    tools: Tools,
    artifact: String,
    _release: Box<dyn std::any::Any>,
}

impl Asking {
    async fn new() -> Self {
        let fixture = published().await;
        let pages = Arc::new(Pages::default());
        fixture.service.bind_agent_pages(pages.clone());
        let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
        let mut tools = client(&fixture).await;
        fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
        let kept = tools.call("publish_file", json!({"path": "plan.md"})).await;
        let artifact = kept["structuredContent"]["artifactId"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            fixture,
            pages,
            tools,
            artifact,
            _release: Box::new(release),
        }
    }

    fn asks(&self) -> Value {
        json!({"artifactId": self.artifact, "access": "public", "name": "trip"})
    }

    async fn answered(&mut self, option: &'static str) -> (Value, ConversationPermission) {
        let service = self.fixture.service.clone();
        let source = self.fixture.source.clone();
        let pages = self.pages.clone();
        let answering = tokio::spawn(async move {
            let reviews = service.test_live_app_reviews(&source).await.unwrap();
            let review = loop {
                if let Some(review) = reviews.reviews().into_iter().next() {
                    break review;
                }
                tokio::task::yield_now().await;
            };
            assert!(pages.published.lock().unwrap().is_empty());
            let answer = reviews.answer(
                &review.execution_id,
                &review.permission_id,
                &review.review,
                option,
                ReviewAnswerer {
                    principal_id: PrincipalId::new("person").unwrap(),
                    surface_id: "desktop".into(),
                    request_id: "answer".into(),
                    owner: true,
                },
            );
            assert_eq!(answer, ReviewAnswer::Ended);
            review
        });
        let asks = self.asks();
        let told = self.tools.call("publish_page", asks).await;
        (told, answering.await.unwrap())
    }
}

#[tokio::test]
async fn spec_pagepub_014_what_the_card_showed_is_published_once_it_is_allowed() {
    let mut asking = Asking::new().await;
    let (told, card) = asking.answered(ALLOW).await;
    assert_eq!(told["isError"], false, "{told}");
    assert_eq!(told["structuredContent"]["version"], 1);
    assert_eq!(
        told["structuredContent"]["url"],
        "https://trip-person.nessa.page/"
    );
    let published = asking.pages.published.lock().unwrap();
    let [(ready, agent, approved)] = published.as_slice() else {
        panic!("published {}", published.len());
    };
    assert_eq!(card.publish.as_ref(), Some(&ready.shown));
    assert_eq!(card.tool_name, "publish_page");
    assert_eq!(
        card.options
            .iter()
            .map(|option| option.id.as_str())
            .collect::<Vec<_>>(),
        [ALLOW, DENY]
    );
    assert!(agent.starts_with(&asking.fixture.source.to_string()));
    assert_eq!(approved.principal_id.as_str(), "person");
}

#[tokio::test]
async fn spec_pagepub_014_a_card_that_is_denied_publishes_nothing() {
    let mut asking = Asking::new().await;
    let (told, _) = asking.answered(DENY).await;
    assert_eq!(refused(&told), "declined");
    assert!(asking.pages.published.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_pagepub_014_nothing_is_asked_about_what_cannot_be_published() {
    let mut asking = Asking::new().await;
    let other = json!({"artifactId": "00000000000000000000000000000009", "access": "private"});
    let told = asking.tools.call("publish_page", other).await;
    assert_eq!(refused(&told), "artifact_not_found");
    let mut missing = asking.asks();
    missing["version"] = json!(7);
    let told = asking.tools.call("publish_page", missing).await;
    assert_eq!(refused(&told), "artifact_not_found");
    assert!(asking.pages.prepared.lock().unwrap().is_empty());
    *asking.pages.refuses.lock().unwrap() = Some("username_needed");
    let asks = asking.asks();
    let told = asking.tools.call("publish_page", asks).await;
    assert_eq!(refused(&told), "username_needed");
    let reviews = asking
        .fixture
        .service
        .test_live_app_reviews(&asking.fixture.source)
        .await
        .unwrap();
    assert!(reviews.reviews().is_empty());
}

#[tokio::test]
async fn spec_pagepub_014_a_turn_that_ends_takes_the_card_with_it() {
    let mut asking = Asking::new().await;
    let service = asking.fixture.service.clone();
    let source = asking.fixture.source.clone();
    let stopping = tokio::spawn(async move {
        let reviews = service.test_live_app_reviews(&source).await.unwrap();
        while reviews.reviews().is_empty() {
            tokio::task::yield_now().await;
        }
        let review = reviews.reviews().remove(0);
        reviews.withdraw(&review.permission_id);
    });
    let asks = asking.asks();
    let told = asking.tools.call("publish_page", asks).await;
    stopping.await.unwrap();
    assert_eq!(refused(&told), "lease_ended");
    assert!(asking.pages.published.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_artifact_is_read_for_publishing_with_or_without_its_chat() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
    let kept = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id =
        |text: &str| nessa_agent_ports::agent_execution::sessions::ArtifactId::parse(text).unwrap();
    let artifact = id(kept["structuredContent"]["artifactId"].as_str().unwrap());
    let other = ConversationCaller {
        principal_id: PrincipalId::new("someone-else").unwrap(),
        ..caller("read")
    };
    drop(release);
    for chat_there in [true, false] {
        if !chat_there {
            let store = &fixture.store;
            let owner = store.artifact(artifact).await.unwrap().unwrap().owner;
            let by = caller("delete").actor().unwrap();
            let keep = nessa_artifacts::application::ChatArtifacts::Keep;
            let released = store.release_chat(fixture.source.clone(), owner, keep, by, 9);
            assert_eq!(released.await.unwrap().outcome.unlinked.len(), 1);
        }
        let (read, version, bytes) = fixture
            .artifacts
            .readable_artifact_version(
                &nessa_chat_ports::ChatCaller::from(&caller("read")),
                artifact,
                1,
            )
            .await
            .unwrap();
        assert_eq!((read.name.as_str(), version.number), ("plan.md", 1));
        assert_eq!(bytes, b"# Plan\n");
        for (who, artifact) in [(&other, artifact), (&caller("read"), id(&"f".repeat(32)))] {
            assert!(matches!(
                fixture
                    .artifacts
                    .readable_artifact(&nessa_chat_ports::ChatCaller::from(who), artifact)
                    .await,
                Err(nessa_chat_ports::ChatPortError::ArtifactNotFound)
            ));
        }
    }
}
