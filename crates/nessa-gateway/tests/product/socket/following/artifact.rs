use super::super::artifacts::library;
use super::*;
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_chat_artifacts::ArtifactReach;
use nessa_gateway_follows::contract_tests::{whole_contract, SourceHarness};
use nessa_gateway_follows::{Followed, Read, Then};
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_work::following::OneArtifact;
use std::sync::atomic::AtomicUsize;

struct ArtifactFixture {
    inner: SubscriptionFixture,
    artifact: String,
    comments: AtomicUsize,
}

impl ArtifactFixture {
    async fn new() -> Self {
        let inner = library().await;
        let artifact = inner.note("plan.md").await;
        Self {
            inner,
            artifact,
            comments: AtomicUsize::new(0),
        }
    }

    fn id(&self) -> ArtifactId {
        ArtifactId::parse(&self.artifact).unwrap()
    }

    async fn stands(&self) -> u64 {
        let caller = caller(&self.inner.session, "look".into());
        let read = self
            .inner
            .state
            .conversation
            .artifacts
            .as_ref()
            .unwrap()
            .readable_artifact(&nessa_chat_ports::ChatCaller::from(&caller), self.id())
            .await;
        read.unwrap().change
    }
}

#[async_trait]
impl SourceHarness for ArtifactFixture {
    type Source = OneArtifact;

    async fn follow(&self) -> OneArtifact {
        OneArtifact::new(self.inner.state.conversation.artifacts.clone(), self.id())
    }

    fn caller(&self) -> Admitted<ArtifactReach> {
        Admitted {
            session: self.inner.session.clone(),
            proof: ArtifactReach::Artifact,
        }
    }

    async fn change(&self) -> String {
        let count = self.comments.fetch_add(1, Ordering::SeqCst);
        let ask = json!({"requestId": format!("comment {count}"), "artifactId": self.artifact, "version": 1, "text": "Shorter."});
        self.inner.carried_out("artifacts.addComment", ask).await;
        format!("\"revision\":{}", self.stands().await)
    }
}

impl Client {
    async fn follow_artifact(&mut self, follow: &str, artifact: &str) -> Value {
        let ask = json!({"followId": follow, "artifactId": artifact});
        self.ask("artifacts.follow", ask).await
    }

    async fn stands(&mut self, follow: &str) -> (u64, u64) {
        let told = self.told(follow).await;
        assert_eq!(told["event"], "follows.changed", "{told}");
        let change = &told["payload"]["change"];
        (
            change["version"].as_u64().unwrap(),
            change["revision"].as_u64().unwrap(),
        )
    }
}

#[tokio::test]
async fn spec_artstore_028_an_artifact_keeps_what_every_source_promises() {
    whole_contract(&ArtifactFixture::new().await).await;
}

#[tokio::test]
async fn spec_artstore_028_a_follower_hears_each_change() {
    let ArtifactFixture {
        inner, artifact, ..
    } = ArtifactFixture::new().await;
    let folder = json!({"requestId": "folder", "name": "Trips", "place": {}});
    let folder = inner.carried_out("folders.create", folder).await["folder"]["folderId"].clone();
    let other = inner.note("other.md").await;
    let mut client = inner.connect();
    assert_eq!(client.follow_artifact("plan", &artifact).await["ok"], true);
    let (version, mut at) = client.stands("plan").await;
    assert_eq!(version, 1);
    for (method, params) in [
        (
            "artifacts.rename",
            json!({"requestId": "rename", "artifactId": artifact, "ifName": "plan.md", "name": "trip.md"}),
        ),
        (
            "artifacts.move",
            json!({"requestId": "move", "artifactId": artifact, "place": {"folderId": folder}}),
        ),
        (
            "folders.delete",
            json!({"requestId": "empty", "folderId": folder}),
        ),
        (
            "artifacts.addComment",
            json!({"requestId": "comment", "artifactId": artifact, "version": 1, "text": "Shorter."}),
        ),
    ] {
        inner.carried_out(method, params).await;
        let (_, now) = client.stands("plan").await;
        assert!(now > at, "{method}: {now} after {at}");
        at = now;
    }
    let elsewhere = json!({"requestId": "elsewhere", "artifactId": other, "version": 1, "text": "Not this one."});
    inner.carried_out("artifacts.addComment", elsewhere).await;
    client.nothing_told("plan").await;
    let stopped = client
        .ask("follows.stop", json!({"followId": "plan"}))
        .await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    inner.delete_note(&artifact).await;
    client.nothing_told("plan").await;
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_deleted_artifact_ends_its_follow() {
    let ArtifactFixture {
        inner, artifact, ..
    } = ArtifactFixture::new().await;
    let mut client = inner.connect();
    client.follow_artifact("plan", &artifact).await;
    client.stands("plan").await;
    inner.delete_note(&artifact).await;
    assert_eq!(refusal(&client.told("plan").await), "artifact_not_found");
    client.follow_artifact("again", &artifact).await;
    assert_eq!(refusal(&client.told("again").await), "artifact_not_found");
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_stranger_follows_nothing() {
    let fixture = ArtifactFixture::new().await;
    let ArtifactFixture {
        inner, artifact, ..
    } = &fixture;
    let mut client = inner.connect();
    client.follow_artifact("plan", artifact).await;
    client.stands("plan").await;
    grants(&inner.authority, &["machines.read", "agents.read"]);
    let mut stranger = inner.connect();
    stranger.follow_artifact("plan", artifact).await;
    assert_eq!(refusal(&stranger.told("plan").await), "not_allowed");
    let gone = caller(&inner.session, "elsewhere".into());
    let deleted = inner
        .state
        .conversation
        .artifacts
        .as_ref()
        .unwrap()
        .delete_artifact(nessa_chat_ports::ChatCaller::from(&gone), fixture.id())
        .await;
    deleted.unwrap();
    assert_eq!(refusal(&client.told("plan").await), "not_allowed");
    stranger.close().await;
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_paired_device_and_another_person_follow_nothing() {
    let allowed = nessa_types::permissions::person_and(&[]);
    for (principal, paired, refused) in [
        ("someone-else", false, "artifact_not_found"),
        ("principal", true, "not_allowed"),
    ] {
        let ArtifactFixture {
            inner, artifact, ..
        } = ArtifactFixture::new().await;
        let inner = if paired {
            inner.with_devices(this_device(true))
        } else {
            inner.signed_in_as(principal, &allowed).await
        };
        let mut client = inner.connect();
        client.follow_artifact("plan", &artifact).await;
        let told = client.told("plan").await;
        assert_eq!(refusal(&told), refused, "{principal}");
        client.close().await;
    }
}

#[tokio::test]
async fn spec_artstore_029_an_artifact_no_one_can_name_is_refused_at_once() {
    let inner = library().await;
    let mut client = inner.connect();
    let answer = client.follow_artifact("plan", "plan.md").await;
    assert_eq!(answer["error"]["code"], "invalid_request", "{answer}");
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_gateway_that_keeps_no_artifacts_says_so_for_good() {
    let inner = SubscriptionFixture::new().await;
    grants(&inner.authority, &["sessions.history", "artifacts.read"]);
    let mut client = inner.connect();
    let artifact = ArtifactId::from_bytes([7; 16]).to_string();
    client.follow_artifact("plan", &artifact).await;
    assert_eq!(refusal(&client.told("plan").await), "not_supported");
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_who_may_read_it_is_asked_again_each_minute() {
    let fixture = ArtifactFixture::new().await;
    let read = fixture.follow().await.read(&fixture.caller(), None).await;
    let Ok(Read {
        then: Then::Rest { look_again, .. },
        ..
    }) = read
    else {
        panic!("a readable artifact was not read");
    };
    assert_eq!(look_again, Some(Duration::from_secs(60)));
}
